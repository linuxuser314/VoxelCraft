mod furnace;
#[cfg(test)]
mod tests;
mod transfer;

use furnace::FurnaceState;
pub use furnace::{
    FURNACE_SLOT_FUEL, FURNACE_SLOT_INPUT, FURNACE_SLOT_OUTPUT, FURNACE_SMELT_TICKS,
};
// KEEP: Re-export container drag preview so world::container::* and world::* callers stay intact.
pub use transfer::preview_container_drag_distribute;

// KEEP: Re-export smelting types moved to crafting::smelting so world::container::* callers stay intact.
pub use crate::crafting::{SMELTING_JSON_PATH, SmeltRecipe, SmeltingTable};

use crate::{
    BlockInteraction, GameMode, HOTBAR_SLOTS, ItemKind, ItemRegistry, PlayerInventory,
    SlotClickAction, SlotDelta, SlotStack, dedup_slot_deltas,
};

/// Enchanting table slot indices.
pub const ENCHANT_SLOT_TARGET: usize = 0;
pub const ENCHANT_SLOT_LAPIS: usize = 1;

/// Anvil slot indices.
pub const ANVIL_SLOT_LEFT: usize = 0;
pub const ANVIL_SLOT_RIGHT: usize = 1;
pub const ANVIL_SLOT_OUTPUT: usize = 2;

/// Brewing stand slot indices.
pub const BREWING_SLOT_FUEL: usize = 0;
pub const BREWING_SLOT_INGREDIENT: usize = 1;

/// Authoritative container screen type shared by server simulation, protocol, and client UI.
// KEEP: Extend with `Villager`, `Barrel`, `BlastFurnace`, `Smoker`, etc. in future passes;
// each variant maps to its own visual layout and title on the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerKind {
    Chest,
    Furnace,
    EnchantingTable,
    Anvil,
    BrewingStand,
}

impl ContainerKind {
    #[inline]
    pub const fn from_interaction(interact: BlockInteraction) -> Option<Self> {
        match interact {
            BlockInteraction::Chest => Some(Self::Chest),
            BlockInteraction::Furnace => Some(Self::Furnace),
            BlockInteraction::EnchantingTable => Some(Self::EnchantingTable),
            BlockInteraction::Anvil => Some(Self::Anvil),
            BlockInteraction::BrewingStand => Some(Self::BrewingStand),
            BlockInteraction::None | BlockInteraction::CraftingTable => None,
        }
    }

    #[inline]
    pub const fn slot_count(self) -> usize {
        match self {
            Self::Chest => 27,
            Self::Furnace => 3,
            Self::EnchantingTable => 2,
            Self::Anvil => 3,
            Self::BrewingStand => 5,
        }
    }

    /// Persistent containers retain their items in the world when closed and drop them when broken.
    /// Transient containers return their items to the player inventory when closed.
    #[inline]
    pub const fn is_persistent(self) -> bool {
        match self {
            Self::Chest | Self::Furnace | Self::BrewingStand => true,
            Self::EnchantingTable | Self::Anvil => false,
        }
    }

    #[inline]
    pub const fn slot_role(self, idx: usize) -> SlotRole {
        match self {
            Self::Chest => SlotRole::Any,
            Self::Furnace => match idx {
                FURNACE_SLOT_FUEL => SlotRole::Fuel,
                FURNACE_SLOT_OUTPUT => SlotRole::OutputOnly,
                _ => SlotRole::Any,
            },
            Self::EnchantingTable => SlotRole::Any,
            Self::Anvil => match idx {
                ANVIL_SLOT_OUTPUT => SlotRole::OutputOnly,
                _ => SlotRole::Any,
            },
            Self::BrewingStand => SlotRole::Any,
        }
    }

    /// Returns whether `kind` may be placed into container slot `idx` by a player click or drag.
    #[inline]
    pub fn can_accept_in_slot(self, idx: usize, kind: ItemKind, smelting: &SmeltingTable) -> bool {
        if idx >= self.slot_count() {
            return false;
        }
        match self.slot_role(idx) {
            SlotRole::Any => true,
            SlotRole::Fuel => smelting.is_fuel(kind),
            SlotRole::OutputOnly => false,
        }
    }
}

/// Behavioral constraint enforced on both server validation and client drag-distribute previews.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRole {
    /// Accepts any valid block or item.
    Any,
    /// Only accepts registered furnace fuels.
    Fuel,
    /// Take-only result slot (rejects placing items or drag-distributing into it).
    OutputOnly,
}

/// Extensible non-slot container action intent sent from client to server.
// KEEP: Hook for future Villager `SelectTrade { offer_idx }`, Enchanting `PickTier(u8)`,
// and Anvil `SetRename(String)` actions without reshaping the protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContainerAction {
    /// Reserved placeholder action until trade/enchanting interactive buttons are wired.
    Noop,
}

/// Typed per-container runtime metadata synced alongside container slots.
// KEEP: Extend with `Villager { level, xp, offers }` when villager trading is added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContainerMeta {
    None,
    Furnace {
        burn_remaining: u16,
        burn_total: u16,
        smelt_progress: u16,
        smelt_total: u16,
        stored_xp: u32,
    },
}

/// Authoritative container view pushed from server to client on open and state changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerSnapshot {
    pub kind: ContainerKind,
    pub pos: [i32; 3],
    pub slots: Vec<Option<SlotStack>>,
    pub meta: ContainerMeta,
}

impl ContainerSnapshot {
    #[inline]
    pub fn slot(&self, idx: usize) -> Option<SlotStack> {
        self.slots.get(idx).copied().flatten()
    }
}

/// Result of executing a click, quick-move, or drag-distribute against a `ContainerData`.
#[derive(Clone, Debug, Default)]
pub struct ContainerMutation {
    pub container_changed: bool,
    pub inventory_changed: bool,
    pub inventory_deltas: Vec<SlotDelta>,
}

/// Authoritative server-side storage & ticking state for one container instance.
#[derive(Clone, Debug)]
pub struct ContainerData {
    pub kind: ContainerKind,
    slots: Vec<Option<SlotStack>>,
    furnace: FurnaceState,
}

impl ContainerData {
    pub fn new(kind: ContainerKind) -> Self {
        Self {
            kind,
            slots: vec![None; kind.slot_count()],
            furnace: FurnaceState::new(),
        }
    }

    #[inline]
    pub fn slots(&self) -> &[Option<SlotStack>] {
        &self.slots
    }

    #[inline]
    pub fn slot(&self, idx: usize) -> Option<SlotStack> {
        self.slots.get(idx).copied().flatten()
    }

    #[inline]
    pub fn stored_xp(&self) -> u32 {
        self.furnace.stored_xp()
    }

    pub fn meta(&self) -> ContainerMeta {
        match self.kind {
            ContainerKind::Furnace => self.furnace.meta(),
            _ => ContainerMeta::None,
        }
    }

    pub fn snapshot(&self, pos: [i32; 3]) -> ContainerSnapshot {
        ContainerSnapshot {
            kind: self.kind,
            pos,
            slots: self.slots.clone(),
            meta: self.meta(),
        }
    }

    /// Consumes and returns every non-empty stack plus any stored furnace XP (used on block break).
    pub fn drain_all(&mut self) -> (Vec<SlotStack>, u32) {
        let mut drops = Vec::new();
        for slot in &mut self.slots {
            if let Some(stack) = slot.take() {
                drops.push(stack);
            }
        }
        let xp = self.furnace.reset_all();
        (drops, xp)
    }

    /// Returns every occupied slot into `inventory` (used when closing transient containers).
    pub fn clear_into_inventory(
        &mut self,
        inventory: &mut PlayerInventory,
        items: &ItemRegistry,
    ) -> (Vec<(ItemKind, u8)>, Vec<SlotDelta>, bool) {
        let mut overflow = Vec::new();
        let mut raw_deltas = Vec::new();
        let mut changed = false;

        for slot in &mut self.slots {
            if let Some(stack) = slot.take() {
                changed = true;
                let (leftover, deltas) = inventory.insert_slot_stack(stack, items);
                raw_deltas.extend(deltas);
                if leftover > 0 {
                    overflow.push((stack.kind, leftover));
                }
            }
        }

        let deltas = dedup_slot_deltas(inventory, raw_deltas);
        (overflow, deltas, changed)
    }

    /// Handles a mouse/hotkey interaction on container slot `slot_idx`.
    pub fn click_slot(
        &mut self,
        slot_idx: u8,
        action: SlotClickAction,
        inventory: &mut PlayerInventory,
        mode: GameMode,
        items: &ItemRegistry,
        smelting: &SmeltingTable,
    ) -> ContainerMutation {
        let mut res = ContainerMutation::default();
        let idx = slot_idx as usize;
        if mode == GameMode::Spectator || idx >= self.slots.len() {
            return res;
        }

        let role = self.kind.slot_role(idx);
        let prev_slot = self.slots[idx];
        let prev_cursor = inventory.cursor();
        let mut took_from_output = false;

        if role == SlotRole::OutputOnly {
            match action {
                SlotClickAction::Left | SlotClickAction::Right => {
                    if let Some(out) = prev_slot {
                        match prev_cursor {
                            None => {
                                self.slots[idx] = None;
                                inventory.set_cursor(Some(out));
                                took_from_output = true;
                            }
                            Some(mut cur) if cur.can_stack_with(&out) => {
                                let max = cur.kind.max_stack(items);
                                let space = max.saturating_sub(cur.count);
                                if space > 0 {
                                    let take = out.count.min(space);
                                    cur.count += take;
                                    self.slots[idx] = if out.count - take == 0 {
                                        None
                                    } else {
                                        Some(SlotStack {
                                            kind: out.kind,
                                            count: out.count - take,
                                            flags: out.flags,
                                            extra: out.extra,
                                        })
                                    };
                                    inventory.set_cursor(Some(cur));
                                    took_from_output = true;
                                }
                            }
                            Some(_) => {}
                        }
                    }
                }
                SlotClickAction::ShiftLeft => {
                    if let Some(out) = prev_slot {
                        let (leftover, deltas) = inventory.insert_slot_stack(out, items);
                        if !deltas.is_empty() {
                            self.slots[idx] = if leftover == 0 {
                                None
                            } else {
                                Some(SlotStack {
                                    kind: out.kind,
                                    count: leftover,
                                    flags: out.flags,
                                    extra: out.extra,
                                })
                            };
                            res.inventory_deltas = deltas;
                            res.inventory_changed = true;
                            took_from_output = true;
                        }
                    }
                }
                SlotClickAction::SwapHotbar(hotbar_idx) => {
                    let hb = hotbar_idx as usize;
                    if hb < HOTBAR_SLOTS
                        && inventory.slot(hb).is_none()
                        && let Some(out) = prev_slot
                    {
                        self.slots[idx] = None;
                        if let Some(delta) = inventory.set_slot(hb, Some(out)) {
                            res.inventory_deltas.push(delta);
                            res.inventory_changed = true;
                            took_from_output = true;
                        }
                    }
                }
                SlotClickAction::Middle => {
                    if mode == GameMode::Creative
                        && prev_cursor.is_none()
                        && let Some(out) = prev_slot
                    {
                        inventory.set_cursor(Some(SlotStack {
                            kind: out.kind,
                            count: out.kind.max_stack(items),
                            flags: out.flags,
                            extra: out.extra,
                        }));
                    }
                }
            }
        } else {
            let can_place = |kind: ItemKind| self.kind.can_accept_in_slot(idx, kind, smelting);

            match action {
                SlotClickAction::Left => match (prev_cursor, prev_slot) {
                    (None, None) => {}
                    (None, Some(slot_stack)) => {
                        self.slots[idx] = None;
                        inventory.set_cursor(Some(slot_stack));
                    }
                    (Some(cur), None) => {
                        if can_place(cur.kind) {
                            self.slots[idx] = Some(cur);
                            inventory.set_cursor(None);
                        }
                    }
                    (Some(cur), Some(mut slot_stack)) => {
                        if cur.can_stack_with(&slot_stack) {
                            if can_place(cur.kind) {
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
                            }
                        } else if can_place(cur.kind) {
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
                        if can_place(cur.kind) {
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
                    }
                    (Some(cur), Some(mut slot_stack)) => {
                        if cur.can_stack_with(&slot_stack) {
                            if can_place(cur.kind) {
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
                            }
                        } else if can_place(cur.kind) {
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
                        let allowed = hb_stack.is_none_or(|s| can_place(s.kind));
                        if allowed && hb_stack != prev_slot {
                            self.slots[idx] = hb_stack;
                            if let Some(delta) = inventory.set_slot(hb, prev_slot) {
                                res.inventory_deltas.push(delta);
                                res.inventory_changed = true;
                            }
                        }
                    }
                }
            }
        }

        if took_from_output && self.kind == ContainerKind::Furnace && self.furnace.stored_xp() > 0 {
            let xp = self.furnace.take_xp();
            inventory.add_xp(xp as u64);
            res.inventory_changed = true;
            res.container_changed = true;
        }

        if self.slots[idx] != prev_slot {
            // Reset smelt progress immediately if the furnace input item changed kind or emptied.
            if self.kind == ContainerKind::Furnace
                && idx == FURNACE_SLOT_INPUT
                && prev_slot.map(|s| s.kind) != self.slots[idx].map(|s| s.kind)
            {
                self.furnace.reset_smelt_progress();
            }
            res.container_changed = true;
        }

        if inventory.cursor() != prev_cursor {
            res.inventory_changed = true;
        }

        res
    }

    /// Advances this container by one fixed 20 TPS server tick; returns `true` if state changed.
    pub fn tick_one(&mut self, smelting: &SmeltingTable, items: &ItemRegistry) -> bool {
        if self.kind != ContainerKind::Furnace {
            return false;
        }
        self.furnace.tick_one(&mut self.slots, smelting, items)
    }
}
