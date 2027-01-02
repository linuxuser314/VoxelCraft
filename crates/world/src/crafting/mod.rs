mod recipes;
mod smelting;
#[cfg(test)]
mod tests;

// KEEP: Re-export recipe and smelting types so world::crafting::* and world::* stay intact.
pub use recipes::*;
pub use smelting::*;

use crate::{
    GameMode, HOTBAR_SLOTS, INVENTORY_SLOTS, ItemKind, ItemRegistry, PlayerInventory,
    SlotClickAction, SlotDelta, SlotStack,
};

pub const CRAFTING_2X2_SLOTS: usize = 4;
pub const CRAFTING_3X3_SLOTS: usize = 9;
pub const MAX_CRAFTING_SLOTS: usize = 9;

/// Active crafting context: either the 2x2 inventory grid or a 3x3 world crafting table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftingMode {
    Inventory2x2,
    Table3x3 { pos: [i32; 3] },
}

impl CraftingMode {
    #[inline]
    pub const fn dims(self) -> (usize, usize) {
        match self {
            Self::Inventory2x2 => (2, 2),
            Self::Table3x3 { .. } => (3, 3),
        }
    }
}

/// Authoritative snapshot of the active crafting grid sent from server to client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftingSnapshot {
    pub mode: CraftingMode,
    pub slots: [Option<SlotStack>; MAX_CRAFTING_SLOTS],
    pub output: Option<SlotStack>,
}

impl CraftingSnapshot {
    pub const fn empty_2x2() -> Self {
        Self {
            mode: CraftingMode::Inventory2x2,
            slots: [None; MAX_CRAFTING_SLOTS],
            output: None,
        }
    }

    #[inline]
    pub fn slot(&self, idx: usize) -> Option<SlotStack> {
        self.slots.get(idx).copied().flatten()
    }
}

/// Distribution strategy for Minecraft-style drag-to-distribute across container slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragDistributeMode {
    /// Left-mouse drag: splits the cursor stack evenly across targeted slots, keeping remainder on cursor.
    EvenSplit,
    /// Right-mouse drag: places 1 item into each targeted slot in drag order until cursor is depleted.
    SingleEach,
}

/// Identifies a writable slot across player inventory (`0..36`), crafting grids (`0..4`/`0..9`),
/// and unified block/entity containers (`0..N`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerSlot {
    Inventory(u8),
    CraftingInput(u8),
    Container(u8),
}

/// Result of executing a click or drag-distribute against crafting/inventory slots.
#[derive(Clone, Debug, Default)]
pub struct CraftingActionResult {
    pub crafting_changed: bool,
    pub inventory_changed: bool,
    pub inventory_deltas: Vec<SlotDelta>,
}

/// Server-authoritative crafting grid state and manipulation engine (supports 2x2 and 3x3).
#[derive(Clone, Debug)]
pub struct CraftingGrid {
    width: usize,
    height: usize,
    slots: [Option<SlotStack>; MAX_CRAFTING_SLOTS],
    output: Option<SlotStack>,
}

impl Default for CraftingGrid {
    fn default() -> Self {
        Self::new_2x2()
    }
}

impl CraftingGrid {
    pub fn new_2x2() -> Self {
        Self {
            width: 2,
            height: 2,
            slots: [None; MAX_CRAFTING_SLOTS],
            output: None,
        }
    }

    pub fn new_3x3() -> Self {
        Self {
            width: 3,
            height: 3,
            slots: [None; MAX_CRAFTING_SLOTS],
            output: None,
        }
    }

    pub fn reset_to_2x2(&mut self) {
        self.width = 2;
        self.height = 2;
        self.slots = [None; MAX_CRAFTING_SLOTS];
        self.output = None;
    }

    pub fn reset_to_3x3(&mut self) {
        self.width = 3;
        self.height = 3;
        self.slots = [None; MAX_CRAFTING_SLOTS];
        self.output = None;
    }

    #[inline]
    pub fn width(&self) -> usize {
        self.width
    }

    #[inline]
    pub fn height(&self) -> usize {
        self.height
    }

    #[inline]
    pub fn slot_count(&self) -> usize {
        self.width * self.height
    }

    #[inline]
    pub fn slot(&self, idx: usize) -> Option<SlotStack> {
        if idx < self.slot_count() {
            self.slots[idx]
        } else {
            None
        }
    }

    #[inline]
    pub fn output(&self) -> Option<SlotStack> {
        self.output
    }

    pub fn snapshot(&self, mode: CraftingMode) -> CraftingSnapshot {
        CraftingSnapshot {
            mode,
            slots: self.slots,
            output: self.output,
        }
    }

    pub fn recompute_output(&mut self, recipes: &RecipeRegistry) {
        let len = self.slot_count();
        self.output = recipes
            .match_grid(self.width, self.height, &self.slots[..len])
            .map(|r| r.output);
    }

    /// Handles a player click/hotkey on crafting input slot `0..slot_count()`.
    pub fn click_input_slot(
        &mut self,
        slot_idx: u8,
        action: SlotClickAction,
        inventory: &mut PlayerInventory,
        mode: GameMode,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> CraftingActionResult {
        let mut res = CraftingActionResult::default();
        let idx = slot_idx as usize;
        if mode == GameMode::Spectator || idx >= self.slot_count() {
            return res;
        }

        let prev_slot = self.slots[idx];
        let prev_cursor = inventory.cursor();
        let prev_output = self.output;

        match action {
            SlotClickAction::Left => match (prev_cursor, prev_slot) {
                (None, None) => {}
                (None, Some(slot_stack)) => {
                    self.slots[idx] = None;
                    inventory.set_cursor(Some(slot_stack));
                }
                (Some(cur), None) => {
                    self.slots[idx] = Some(cur);
                    inventory.set_cursor(None);
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.can_stack_with(&slot_stack) {
                        let max = cur.kind.max_stack(items);
                        let space = max.saturating_sub(slot_stack.count);
                        if space > 0 {
                            let add = cur.count.min(space);
                            slot_stack.count += add;
                            self.slots[idx] = Some(slot_stack);
                            inventory.set_cursor(if cur.count - add == 0 {
                                None
                            } else {
                                Some(SlotStack {
                                    kind: cur.kind,
                                    count: cur.count - add,
                                    flags: cur.flags,
                                    extra: cur.extra,
                                })
                            });
                        }
                    } else {
                        self.slots[idx] = Some(cur);
                        inventory.set_cursor(Some(slot_stack));
                    }
                }
            },
            SlotClickAction::Right => match (prev_cursor, prev_slot) {
                (None, None) => {}
                (None, Some(slot_stack)) => {
                    let take = slot_stack.count.div_ceil(2);
                    let remain = slot_stack.count - take;
                    self.slots[idx] = if remain == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: slot_stack.kind,
                            count: remain,
                            flags: slot_stack.flags,
                            extra: slot_stack.extra,
                        })
                    };
                    inventory.set_cursor(if take == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: slot_stack.kind,
                            count: take,
                            flags: slot_stack.flags,
                            extra: slot_stack.extra,
                        })
                    });
                }
                (Some(cur), None) => {
                    self.slots[idx] = Some(SlotStack {
                        kind: cur.kind,
                        count: 1,
                        flags: cur.flags,
                        extra: cur.extra,
                    });
                    inventory.set_cursor(if cur.count - 1 == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: cur.kind,
                            count: cur.count - 1,
                            flags: cur.flags,
                            extra: cur.extra,
                        })
                    });
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.can_stack_with(&slot_stack) {
                        let max = cur.kind.max_stack(items);
                        if slot_stack.count < max {
                            slot_stack.count += 1;
                            self.slots[idx] = Some(slot_stack);
                            inventory.set_cursor(if cur.count - 1 == 0 {
                                None
                            } else {
                                Some(SlotStack {
                                    kind: cur.kind,
                                    count: cur.count - 1,
                                    flags: cur.flags,
                                    extra: cur.extra,
                                })
                            });
                        }
                    } else {
                        self.slots[idx] = Some(cur);
                        inventory.set_cursor(Some(slot_stack));
                    }
                }
            },
            SlotClickAction::ShiftLeft => {
                if let Some(src) = prev_slot {
                    let (leftover, deltas) = inventory.insert_slot_stack(src, items);
                    if !deltas.is_empty() {
                        self.slots[idx] = if leftover == 0 {
                            None
                        } else {
                            Some(SlotStack {
                                kind: src.kind,
                                count: leftover,
                                flags: src.flags,
                                extra: src.extra,
                            })
                        };
                        res.inventory_deltas = deltas;
                        res.inventory_changed = true;
                    }
                }
            }
            SlotClickAction::Middle => {
                if mode == GameMode::Creative
                    && prev_cursor.is_none()
                    && let Some(slot_stack) = prev_slot
                {
                    let max = slot_stack.kind.max_stack(items);
                    inventory.set_cursor(Some(SlotStack {
                        kind: slot_stack.kind,
                        count: max,
                        flags: slot_stack.flags,
                        extra: slot_stack.extra,
                    }));
                }
            }
            SlotClickAction::SwapHotbar(hotbar_idx) => {
                let hb = hotbar_idx as usize;
                if hb < HOTBAR_SLOTS {
                    let hb_stack = inventory.slot(hb);
                    if hb_stack != prev_slot {
                        self.slots[idx] = hb_stack;
                        if let Some(delta) = inventory.set_slot(hb, prev_slot) {
                            res.inventory_deltas.push(delta);
                            res.inventory_changed = true;
                        }
                    }
                }
            }
        }

        if self.slots[idx] != prev_slot {
            self.recompute_output(recipes);
            res.crafting_changed = true;
        } else if self.output != prev_output {
            res.crafting_changed = true;
        }

        if inventory.cursor() != prev_cursor {
            res.inventory_changed = true;
        }

        res
    }

    /// Handles a player click/hotkey on the take-only crafting result slot (dupe-proof).
    pub fn click_output_slot(
        &mut self,
        action: SlotClickAction,
        inventory: &mut PlayerInventory,
        mode: GameMode,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> CraftingActionResult {
        let mut res = CraftingActionResult::default();
        if mode == GameMode::Spectator {
            return res;
        }
        let Some(initial_out) = self.output else {
            return res;
        };

        match action {
            SlotClickAction::Left | SlotClickAction::Right => {
                let next_cursor = match inventory.cursor() {
                    None => Some(initial_out),
                    Some(cur) if cur.can_stack_with(&initial_out) => {
                        let max = cur.kind.max_stack(items) as u16;
                        let combined = cur.count as u16 + initial_out.count as u16;
                        if combined <= max {
                            Some(SlotStack {
                                kind: cur.kind,
                                count: combined as u8,
                                flags: cur.flags,
                                extra: cur.extra,
                            })
                        } else {
                            None
                        }
                    }
                    Some(_) => None,
                };

                if let Some(new_cur) = next_cursor {
                    inventory.set_cursor(Some(new_cur));
                    self.consume_one_craft(recipes);
                    res.inventory_changed = true;
                    res.crafting_changed = true;
                }
            }
            SlotClickAction::ShiftLeft => {
                let mut raw_deltas = Vec::new();
                let mut crafted_any = false;
                // WHY: Cap loop iterations at 64 (max single-slot stack size) and require
                // `can_fit_exact` before consuming inputs so shift-craft never loses items.
                for _ in 0..64 {
                    let Some(out) = self.output else {
                        break;
                    };
                    if out.kind != initial_out.kind
                        || !inventory.can_fit_exact(out.kind, out.count, items)
                    {
                        break;
                    }
                    let (leftover, deltas) =
                        inventory.insert_stack(out.kind, out.count as u16, items);
                    debug_assert_eq!(leftover, 0);
                    raw_deltas.extend(deltas);
                    self.consume_one_craft(recipes);
                    crafted_any = true;
                }
                if crafted_any {
                    res.inventory_deltas = dedup_slot_deltas(inventory, raw_deltas);
                    res.inventory_changed = true;
                    res.crafting_changed = true;
                }
            }
            SlotClickAction::SwapHotbar(hotbar_idx) => {
                let hb = hotbar_idx as usize;
                if hb < HOTBAR_SLOTS
                    && inventory.slot(hb).is_none()
                    && let Some(delta) = inventory.set_slot(hb, Some(initial_out))
                {
                    self.consume_one_craft(recipes);
                    res.inventory_deltas.push(delta);
                    res.inventory_changed = true;
                    res.crafting_changed = true;
                }
            }
            SlotClickAction::Middle => {
                if mode == GameMode::Creative && inventory.cursor().is_none() {
                    let max = initial_out.kind.max_stack(items);
                    inventory.set_cursor(Some(SlotStack {
                        kind: initial_out.kind,
                        count: max,
                        flags: initial_out.flags,
                        extra: initial_out.extra,
                    }));
                    res.inventory_changed = true;
                }
            }
        }

        res
    }

    /// Server-authoritative drag-to-distribute from the held cursor across any ordered set of
    /// player inventory and crafting input slots (strictly item-conserving and dupe-proof).
    pub fn apply_drag_distribute(
        &mut self,
        drag_mode: DragDistributeMode,
        targets: &[ContainerSlot],
        inventory: &mut PlayerInventory,
        game_mode: GameMode,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> CraftingActionResult {
        let mut res = CraftingActionResult::default();
        if game_mode == GameMode::Spectator || targets.is_empty() {
            return res;
        }
        let Some(cursor) = inventory.cursor() else {
            return res;
        };

        let max_stack = cursor.kind.max_stack(items);
        let craft_len = self.slot_count();

        // Deduplicate & validate targets in drag order (capped at total unique container slots).
        let mut valid: Vec<ContainerSlot> =
            Vec::with_capacity(targets.len().min(INVENTORY_SLOTS + MAX_CRAFTING_SLOTS));
        for &target in targets {
            if valid.contains(&target) {
                continue;
            }
            let current = match target {
                ContainerSlot::Inventory(idx) if (idx as usize) < INVENTORY_SLOTS => {
                    inventory.slot(idx as usize)
                }
                ContainerSlot::CraftingInput(idx) if (idx as usize) < craft_len => {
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
                ContainerSlot::CraftingInput(idx) => {
                    self.slots[idx as usize].map_or(0, |s| s.count)
                }
                ContainerSlot::Container(_) => continue,
            };
            let space = max_stack.saturating_sub(current_count);
            let add = share.min(space).min(remaining);
            if add == 0 {
                continue;
            }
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
                ContainerSlot::CraftingInput(idx) => {
                    self.slots[idx as usize] = next_stack;
                    res.crafting_changed = true;
                }
                ContainerSlot::Container(_) => continue,
            }
            remaining -= add;
        }

        if remaining != cursor.count {
            inventory.set_cursor(SlotStack::new(cursor.kind, remaining));
            res.inventory_changed = true;
        }
        if res.crafting_changed {
            self.recompute_output(recipes);
        }
        if !raw_deltas.is_empty() {
            res.inventory_deltas = dedup_slot_deltas(inventory, raw_deltas);
        }

        res
    }

    /// Returns every occupied crafting grid slot back into `inventory`, collecting any
    /// overflow stacks that should be dropped into the world when closing the screen.
    pub fn clear_into_inventory(
        &mut self,
        inventory: &mut PlayerInventory,
        items: &ItemRegistry,
    ) -> (Vec<(ItemKind, u8)>, Vec<SlotDelta>, bool) {
        let mut overflow = Vec::new();
        let mut raw_deltas = Vec::new();
        let mut grid_changed = self.output.take().is_some();

        for idx in 0..MAX_CRAFTING_SLOTS {
            if let Some(stack) = self.slots[idx].take() {
                grid_changed = true;
                let (leftover, deltas) = inventory.insert_slot_stack(stack, items);
                raw_deltas.extend(deltas);
                if leftover > 0 {
                    overflow.push((stack.kind, leftover));
                }
            }
        }

        let deltas = dedup_slot_deltas(inventory, raw_deltas);
        (overflow, deltas, grid_changed)
    }

    fn consume_one_craft(&mut self, recipes: &RecipeRegistry) {
        let len = self.slot_count();
        for idx in 0..len {
            if let Some(stack) = self.slots[idx] {
                self.slots[idx] = SlotStack::new(stack.kind, stack.count - 1);
            }
        }
        self.recompute_output(recipes);
    }
}

/// Pure read-only preview of a drag-distribute operation mirroring `CraftingGrid::apply_drag_distribute`.
/// Returns `(projected_cursor_remaining, projected_slot_stacks)` for live client UI feedback.
pub fn preview_drag_distribute(
    drag_mode: DragDistributeMode,
    cursor: SlotStack,
    targets: &[ContainerSlot],
    inventory: &PlayerInventory,
    crafting: &CraftingSnapshot,
    max_stack: u8,
) -> (u8, Vec<(ContainerSlot, SlotStack)>) {
    let (w, h) = crafting.mode.dims();
    let craft_len = w * h;
    let mut valid: Vec<ContainerSlot> =
        Vec::with_capacity(targets.len().min(INVENTORY_SLOTS + MAX_CRAFTING_SLOTS));

    for &target in targets {
        if valid.contains(&target) {
            continue;
        }
        let current = match target {
            ContainerSlot::Inventory(idx) if (idx as usize) < INVENTORY_SLOTS => {
                inventory.slot(idx as usize)
            }
            ContainerSlot::CraftingInput(idx) if (idx as usize) < craft_len => {
                crafting.slot(idx as usize)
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
            ContainerSlot::CraftingInput(idx) => crafting.slot(idx as usize).map_or(0, |s| s.count),
            ContainerSlot::Container(_) => continue,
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

/// Collapses multiple writes to the same inventory slot into one delta per slot using final state.
pub fn dedup_slot_deltas(inventory: &PlayerInventory, deltas: Vec<SlotDelta>) -> Vec<SlotDelta> {
    let mut seen = [false; INVENTORY_SLOTS];
    let mut out = Vec::new();
    for d in deltas {
        let idx = d.slot as usize;
        if idx < INVENTORY_SLOTS && !seen[idx] {
            seen[idx] = true;
            out.push(SlotDelta {
                slot: d.slot,
                stack: inventory.slot(idx),
            });
        }
    }
    out
}
