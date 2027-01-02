use crate::{
    ContainerSlot, DragDistributeMode, GameMode, INVENTORY_SLOTS, ItemRegistry, PlayerInventory,
    SlotStack, dedup_slot_deltas,
};

use super::{
    ANVIL_SLOT_LEFT, ANVIL_SLOT_RIGHT, BREWING_SLOT_FUEL, BREWING_SLOT_INGREDIENT, ContainerData,
    ContainerKind, ContainerMutation, ContainerSnapshot, ENCHANT_SLOT_LAPIS, ENCHANT_SLOT_TARGET,
    FURNACE_SLOT_FUEL, FURNACE_SLOT_INPUT, SmeltingTable,
};

impl ContainerData {
    /// Shift+Click from a player inventory slot into this container using per-kind smart routing.
    /// Returns `(moved_any, mutation)` so callers can fall back to hotbar<->main transfer if `false`.
    pub fn quick_insert_from_player(
        &mut self,
        player_slot: u8,
        inventory: &mut PlayerInventory,
        mode: GameMode,
        items: &ItemRegistry,
        smelting: &SmeltingTable,
    ) -> (bool, ContainerMutation) {
        let mut res = ContainerMutation::default();
        if mode == GameMode::Spectator || (player_slot as usize) >= INVENTORY_SLOTS {
            return (false, res);
        }
        let Some(src) = inventory.slot(player_slot as usize) else {
            return (false, res);
        };

        let target_slots: Vec<usize> = match self.kind {
            ContainerKind::Chest => (0..self.slots.len()).collect(),
            ContainerKind::Furnace => {
                let mut order = Vec::with_capacity(2);
                if smelting.recipe(src.kind).is_some() {
                    order.push(FURNACE_SLOT_INPUT);
                }
                if smelting.is_fuel(src.kind) {
                    order.push(FURNACE_SLOT_FUEL);
                }
                order
            }
            ContainerKind::EnchantingTable => {
                if smelting.lapis_lazuli() == Some(src.kind) {
                    vec![ENCHANT_SLOT_LAPIS, ENCHANT_SLOT_TARGET]
                } else {
                    vec![ENCHANT_SLOT_TARGET, ENCHANT_SLOT_LAPIS]
                }
            }
            ContainerKind::Anvil => vec![ANVIL_SLOT_LEFT, ANVIL_SLOT_RIGHT],
            ContainerKind::BrewingStand => {
                if smelting.blaze_powder() == Some(src.kind) {
                    vec![BREWING_SLOT_FUEL, BREWING_SLOT_INGREDIENT, 2, 3, 4]
                } else {
                    vec![BREWING_SLOT_INGREDIENT, 2, 3, 4, BREWING_SLOT_FUEL]
                }
            }
        };

        if target_slots.is_empty() {
            return (false, res);
        }

        let max_stack = src.kind.max_stack(items);
        let mut remaining = src.count;

        // Pass 1: merge into existing partial stacks.
        for &idx in &target_slots {
            if remaining == 0 {
                break;
            }
            if !self.kind.can_accept_in_slot(idx, src.kind, smelting) {
                continue;
            }
            if let Some(dst) = self.slots[idx].as_mut()
                && dst.kind == src.kind
                && dst.count < max_stack
            {
                let add = remaining.min(max_stack - dst.count);
                dst.count += add;
                remaining -= add;
                res.container_changed = true;
            }
        }

        // Pass 2: occupy empty slots.
        for &idx in &target_slots {
            if remaining == 0 {
                break;
            }
            if !self.kind.can_accept_in_slot(idx, src.kind, smelting) {
                continue;
            }
            if self.slots[idx].is_none() {
                let add = remaining.min(max_stack);
                // WHY: Preserve cold-pool metadata handle when transferring into an empty container slot.
                self.slots[idx] = Some(SlotStack {
                    kind: src.kind,
                    count: add,
                    flags: src.flags,
                    extra: src.extra,
                });
                remaining -= add;
                res.container_changed = true;
            }
        }

        if remaining == src.count {
            return (false, res);
        }

        let next_src = SlotStack::new(src.kind, remaining);
        if let Some(delta) = inventory.set_slot(player_slot as usize, next_src) {
            res.inventory_deltas.push(delta);
            res.inventory_changed = true;
        }
        (true, res)
    }

    /// Server-authoritative drag-to-distribute across player inventory & this container's slots.
    pub fn apply_drag_distribute(
        &mut self,
        drag_mode: DragDistributeMode,
        targets: &[ContainerSlot],
        inventory: &mut PlayerInventory,
        game_mode: GameMode,
        items: &ItemRegistry,
        smelting: &SmeltingTable,
    ) -> ContainerMutation {
        let mut res = ContainerMutation::default();
        if game_mode == GameMode::Spectator || targets.is_empty() {
            return res;
        }
        let Some(cursor) = inventory.cursor() else {
            return res;
        };

        let max_stack = cursor.kind.max_stack(items);
        let mut valid: Vec<ContainerSlot> =
            Vec::with_capacity(targets.len().min(INVENTORY_SLOTS + self.slots.len()));

        for &target in targets {
            if valid.contains(&target) {
                continue;
            }
            let current = match target {
                ContainerSlot::Inventory(idx) if (idx as usize) < INVENTORY_SLOTS => {
                    inventory.slot(idx as usize)
                }
                ContainerSlot::Container(idx)
                    if self
                        .kind
                        .can_accept_in_slot(idx as usize, cursor.kind, smelting) =>
                {
                    self.slots[idx as usize]
                }
                _ => continue,
            };
            let eligible = match current {
                None => true,
                Some(s) => s.kind == cursor.kind && s.count < max_stack,
            };
            if eligible {
                valid.push(target);
            }
        }

        if valid.is_empty() {
            return res;
        }

        let share = match drag_mode {
            DragDistributeMode::EvenSplit => cursor.count / (valid.len() as u8),
            DragDistributeMode::SingleEach => 1,
        };
        if share == 0 {
            return res;
        }

        let mut remaining = cursor.count;
        let mut raw_deltas = Vec::new();
        for target in valid {
            if remaining == 0 {
                break;
            }
            let current_count = match target {
                ContainerSlot::Inventory(idx) => {
                    inventory.slot(idx as usize).map_or(0, |s| s.count)
                }
                ContainerSlot::Container(idx) => self.slots[idx as usize].map_or(0, |s| s.count),
                ContainerSlot::CraftingInput(_) => continue,
            };
            let space = max_stack.saturating_sub(current_count);
            let add = share.min(space).min(remaining);
            if add == 0 {
                continue;
            }
            // WHY: Keep cursor cold-pool handle intact when distributing stacks across slots.
            let next_stack = Some(SlotStack {
                kind: cursor.kind,
                count: current_count + add,
                flags: cursor.flags,
                extra: cursor.extra,
            });
            match target {
                ContainerSlot::Inventory(idx) => {
                    if let Some(delta) = inventory.set_slot(idx as usize, next_stack) {
                        raw_deltas.push(delta);
                        res.inventory_changed = true;
                    }
                }
                ContainerSlot::Container(idx) => {
                    self.slots[idx as usize] = next_stack;
                    res.container_changed = true;
                }
                ContainerSlot::CraftingInput(_) => continue,
            }
            remaining -= add;
        }

        if remaining != cursor.count {
            inventory.set_cursor(SlotStack::new(cursor.kind, remaining));
            res.inventory_changed = true;
        }
        if !raw_deltas.is_empty() {
            res.inventory_deltas = dedup_slot_deltas(inventory, raw_deltas);
        }
        res
    }
}

/// Pure read-only preview of a drag-distribute operation across inventory and an open container.
pub fn preview_container_drag_distribute(
    drag_mode: DragDistributeMode,
    cursor: SlotStack,
    targets: &[ContainerSlot],
    inventory: &PlayerInventory,
    container: &ContainerSnapshot,
    smelting: &SmeltingTable,
    max_stack: u8,
) -> (u8, Vec<(ContainerSlot, SlotStack)>) {
    let mut valid: Vec<ContainerSlot> =
        Vec::with_capacity(targets.len().min(INVENTORY_SLOTS + container.slots.len()));

    for &target in targets {
        if valid.contains(&target) {
            continue;
        }
        let current = match target {
            ContainerSlot::Inventory(idx) if (idx as usize) < INVENTORY_SLOTS => {
                inventory.slot(idx as usize)
            }
            ContainerSlot::Container(idx)
                if container
                    .kind
                    .can_accept_in_slot(idx as usize, cursor.kind, smelting) =>
            {
                container.slot(idx as usize)
            }
            _ => continue,
        };
        let eligible = match current {
            None => true,
            Some(s) => s.kind == cursor.kind && s.count < max_stack,
        };
        if eligible {
            valid.push(target);
        }
    }

    if valid.is_empty() {
        return (cursor.count, Vec::new());
    }

    let share = match drag_mode {
        DragDistributeMode::EvenSplit => cursor.count / (valid.len() as u8),
        DragDistributeMode::SingleEach => 1,
    };
    if share == 0 {
        return (cursor.count, Vec::new());
    }

    let mut remaining = cursor.count;
    let mut projected = Vec::with_capacity(valid.len());
    for target in valid {
        if remaining == 0 {
            break;
        }
        let current_count = match target {
            ContainerSlot::Inventory(idx) => inventory.slot(idx as usize).map_or(0, |s| s.count),
            ContainerSlot::Container(idx) => container.slot(idx as usize).map_or(0, |s| s.count),
            ContainerSlot::CraftingInput(_) => continue,
        };
        let space = max_stack.saturating_sub(current_count);
        let add = share.min(space).min(remaining);
        if add == 0 {
            continue;
        }
        projected.push((
            target,
            SlotStack {
                kind: cursor.kind,
                count: current_count + add,
                flags: cursor.flags,
                extra: cursor.extra,
            },
        ));
        remaining -= add;
    }

    (remaining, projected)
}
