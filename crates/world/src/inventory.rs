use crate::{
    BLOCK_AIR, BLOCK_BRICK, BLOCK_CRAFTING_TABLE, BLOCK_DIRT, BLOCK_GLASS, BLOCK_GRASS,
    BLOCK_OAK_LOG, BLOCK_OAK_PLANKS, BLOCK_SAND, BLOCK_STONE, BlockRegistry, DropKind, GameMode,
    ItemRegistry, PickupReceiver,
};

pub const HOTBAR_SLOTS: usize = 9;
pub const MAIN_INVENTORY_SLOTS: usize = 27;
pub const INVENTORY_SLOTS: usize = HOTBAR_SLOTS + MAIN_INVENTORY_SLOTS;
pub const DEFAULT_BLOCK_MAX_STACK: u8 = 64;

/// Returns the XP needed to advance from `level` to `level + 1` using the vanilla Minecraft piecewise curve.
#[inline]
pub fn xp_needed_for_level(level: u32) -> u64 {
    if level <= 15 {
        (7 + 2 * level) as u64
    } else if level <= 30 {
        (37 + 5 * (level - 15)) as u64
    } else {
        (112 + 9 * (level - 30)) as u64
    }
}

/// Converts cumulative `xp_total` into `(level, progress_in_0_to_1)` using the vanilla Minecraft curve.
pub fn xp_to_level_and_progress(xp_total: u64) -> (u32, f32) {
    let mut remaining = xp_total;
    let mut level: u32 = 0;
    loop {
        let needed = xp_needed_for_level(level);
        if remaining < needed {
            return (level, (remaining as f32 / needed as f32).clamp(0.0, 1.0));
        }
        remaining -= needed;
        level = level.saturating_add(1);
    }
}

/// Starter hotbar blocks retained as an optional preset for tests/dev helpers.
// KEEP: New sessions start empty (`PlayerInventory::new()`) now that Creative catalog & crafting exist.
pub const STARTER_HOTBAR_BLOCKS: [u8; HOTBAR_SLOTS] = [
    BLOCK_STONE,
    BLOCK_GRASS,
    BLOCK_DIRT,
    BLOCK_OAK_PLANKS,
    BLOCK_BRICK,
    BLOCK_OAK_LOG,
    BLOCK_GLASS,
    BLOCK_SAND,
    BLOCK_CRAFTING_TABLE,
];

/// Any holdable inventory entry (placeable block or non-block item).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Block(u8),
    Item(u16),
}

impl ItemKind {
    #[inline]
    pub const fn from_drop_kind(kind: DropKind) -> Option<Self> {
        match kind {
            DropKind::Block(id) => Some(Self::Block(id)),
            DropKind::Item(id) => Some(Self::Item(id)),
            DropKind::Xp => None,
        }
    }

    #[inline]
    pub const fn to_drop_kind(self) -> DropKind {
        match self {
            Self::Block(id) => DropKind::Block(id),
            Self::Item(id) => DropKind::Item(id),
        }
    }

    #[inline]
    pub const fn block_id(self) -> Option<u8> {
        match self {
            Self::Block(id) => Some(id),
            Self::Item(_) => None,
        }
    }

    #[inline]
    pub const fn item_id(self) -> Option<u16> {
        match self {
            Self::Item(id) => Some(id),
            Self::Block(_) => None,
        }
    }

    #[inline]
    pub fn is_valid(self, blocks: &BlockRegistry, items: &ItemRegistry) -> bool {
        match self {
            Self::Block(id) => id != BLOCK_AIR && blocks.get(id).defined,
            Self::Item(id) => items.get(id).is_some(),
        }
    }

    #[inline]
    pub fn max_stack(self, items: &ItemRegistry) -> u8 {
        match self {
            Self::Block(_) => DEFAULT_BLOCK_MAX_STACK,
            Self::Item(id) => items.max_stack(id).clamp(1, u8::MAX as u16) as u8,
        }
    }

    /// Returns maximum durability uses (`0` for blocks and non-durable items).
    #[inline]
    pub fn max_durability(self, items: &ItemRegistry) -> u16 {
        match self {
            Self::Block(_) => 0,
            Self::Item(id) => items.max_durability(id),
        }
    }
}

/// Non-empty register-sized (8-byte) stack stored in an inventory slot or held on the UI cursor.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotStack {
    pub kind: ItemKind,
    pub count: u8,
    pub flags: u8,
    // WHY: Niche-optimized `Option<NonZeroU16>` (2 bytes) indexes into `WorldColdPools`
    // only for damaged/named/container stacks; plain stacks stay 0-allocation.
    pub extra: Option<std::num::NonZeroU16>,
}

const _: () = assert!(std::mem::size_of::<SlotStack>() == 8);

impl SlotStack {
    #[inline]
    pub const fn new(kind: ItemKind, count: u8) -> Option<Self> {
        if count == 0 {
            None
        } else {
            Some(Self {
                kind,
                count,
                flags: 0,
                extra: None,
            })
        }
    }

    /// Creates a stack with durability wear allocated in `pools` (`0` damage stays unallocated).
    #[inline]
    pub fn with_damage(
        pools: &mut crate::WorldColdPools,
        kind: ItemKind,
        count: u8,
        damage: u16,
    ) -> Option<Self> {
        if count == 0 {
            return None;
        }
        let extra = if damage > 0 {
            pools
                .durability
                .insert(damage)
                .and_then(|h| std::num::NonZeroU16::new(h.get() as u16))
        } else {
            None
        };
        Some(Self {
            kind,
            count,
            flags: 0,
            extra,
        })
    }

    /// Returns accumulated durability wear stored in `pools`, or `0` for undamaged/plain stacks.
    #[inline]
    pub fn damage(self, pools: &crate::WorldColdPools) -> u16 {
        self.extra
            .and_then(|h| std::num::NonZeroU32::new(h.get() as u32))
            .and_then(|h| pools.durability.get(h).copied())
            .unwrap_or(0)
    }

    /// Returns `true` if `self` and `other` can legally merge into one stack.
    /// Damaged tools/armor (`extra.is_some()`) never stack with differently damaged items.
    #[inline]
    pub fn can_stack_with(&self, other: &Self) -> bool {
        self.kind == other.kind && self.extra == other.extra
    }

    /// Returns `true` if this stack carries any durability wear (`extra.is_some()`).
    #[inline]
    pub const fn is_damaged(&self) -> bool {
        self.extra.is_some()
    }

    /// Returns remaining durability fraction in `[0.0, 1.0]` for durable items, or `None` if non-durable.
    #[inline]
    pub fn durability_fraction(
        &self,
        pools: &crate::WorldColdPools,
        items: &ItemRegistry,
    ) -> Option<f32> {
        let max_dur = self.kind.max_durability(items);
        if max_dur == 0 {
            return None;
        }
        let remaining = max_dur.saturating_sub(self.damage(pools));
        Some((remaining as f32 / max_dur as f32).clamp(0.0, 1.0))
    }

    /// Applies `amount` durability wear using `pools`. Frees the cold-pool handle when the
    /// item breaks (`next_damage >= max_durability`) and returns `None` if the stack is depleted.
    pub fn apply_wear(
        mut self,
        pools: &mut crate::WorldColdPools,
        amount: u16,
        items: &ItemRegistry,
    ) -> Option<Self> {
        let max_dur = self.kind.max_durability(items);
        if max_dur == 0 || amount == 0 {
            return Some(self);
        }
        let next_damage = self.damage(pools).saturating_add(amount);
        if next_damage >= max_dur {
            if let Some(h) = self.extra.take()
                && let Some(h32) = std::num::NonZeroU32::new(h.get() as u32)
            {
                pools.durability.remove(h32);
            }
            return Self::new(self.kind, self.count - 1);
        }
        match self.extra {
            Some(h) => {
                if let Some(h32) = std::num::NonZeroU32::new(h.get() as u32)
                    && let Some(slot) = pools.durability.get_mut(h32)
                {
                    *slot = next_damage;
                }
            }
            None => {
                self.extra = pools
                    .durability
                    .insert(next_damage)
                    .and_then(|h| std::num::NonZeroU16::new(h.get() as u16));
            }
        }
        Some(self)
    }
}

/// Single authoritative slot change sent from server to client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotDelta {
    pub slot: u8,
    pub stack: Option<SlotStack>,
}

/// Full authoritative inventory state sent on join or full resync.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InventorySnapshot {
    pub slots: [Option<SlotStack>; INVENTORY_SLOTS],
    pub cursor: Option<SlotStack>,
    pub selected_hotbar: u8,
    pub xp_total: u64,
    pub revision: u32,
}

/// Client click intent against one of the 36 player inventory slots (`0..9` hotbar, `9..36` main).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotClickAction {
    Left,
    Right,
    ShiftLeft,
    /// Creative-only middle-click clone of a full stack into the cursor.
    Middle,
    /// Swap clicked slot with hotbar slot `0..9`.
    SwapHotbar(u8),
}

/// Creative-only catalog operations validated strictly on the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreativeCatalogAction {
    TakeToCursor { kind: ItemKind, full_stack: bool },
    QuickMoveToInventory { kind: ItemKind },
    TrashCursor,
}

/// Authoritative 36-slot player inventory (`0..9` hotbar, `9..36` main storage) plus cursor & XP.
#[derive(Clone, Debug)]
pub struct PlayerInventory {
    slots: [Option<SlotStack>; INVENTORY_SLOTS],
    cursor: Option<SlotStack>,
    selected_hotbar: u8,
    xp_total: u64,
    revision: u32,
}

impl Default for PlayerInventory {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerInventory {
    pub fn new() -> Self {
        Self {
            slots: [None; INVENTORY_SLOTS],
            cursor: None,
            // Slot index 1 = item bar 2 (matches default 1.0x Spectator speed anchor).
            selected_hotbar: 1,
            xp_total: 0,
            revision: 0,
        }
    }

    pub fn with_starter_hotbar() -> Self {
        let mut inv = Self::new();
        for (idx, &block_id) in STARTER_HOTBAR_BLOCKS.iter().enumerate() {
            inv.slots[idx] = Some(SlotStack {
                kind: ItemKind::Block(block_id),
                count: DEFAULT_BLOCK_MAX_STACK,
                flags: 0,
                extra: None,
            });
        }
        inv
    }

    #[inline]
    pub fn slots(&self) -> &[Option<SlotStack>; INVENTORY_SLOTS] {
        &self.slots
    }

    #[inline]
    pub fn slot(&self, index: usize) -> Option<SlotStack> {
        self.slots.get(index).copied().flatten()
    }

    #[inline]
    pub fn cursor(&self) -> Option<SlotStack> {
        self.cursor
    }

    #[inline]
    pub fn set_cursor(&mut self, cursor: Option<SlotStack>) -> bool {
        let normalized = cursor.filter(|s| s.count > 0);
        if self.cursor == normalized {
            return false;
        }
        self.cursor = normalized;
        self.bump_revision();
        true
    }

    /// Writes a single slot directly and bumps revision if the slot changed.
    pub fn set_slot(&mut self, index: usize, stack: Option<SlotStack>) -> Option<SlotDelta> {
        if index >= INVENTORY_SLOTS {
            return None;
        }
        let normalized = stack.filter(|s| s.count > 0);
        if self.slots[index] == normalized {
            return None;
        }
        self.slots[index] = normalized;
        self.bump_revision();
        Some(SlotDelta {
            slot: index as u8,
            stack: normalized,
        })
    }

    #[inline]
    pub fn selected_hotbar(&self) -> u8 {
        self.selected_hotbar
    }

    #[inline]
    pub fn selected_stack(&self) -> Option<SlotStack> {
        self.slot(self.selected_hotbar as usize)
    }

    /// Returns the placeable block ID in the active hotbar slot, or `BLOCK_AIR` if empty/non-block.
    #[inline]
    pub fn selected_block_id(&self) -> u8 {
        self.selected_stack()
            .and_then(|s| s.kind.block_id())
            .unwrap_or(BLOCK_AIR)
    }

    #[inline]
    pub fn xp_total(&self) -> u64 {
        self.xp_total
    }

    #[inline]
    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn snapshot(&self) -> InventorySnapshot {
        InventorySnapshot {
            slots: self.slots,
            cursor: self.cursor,
            selected_hotbar: self.selected_hotbar,
            xp_total: self.xp_total,
            revision: self.revision,
        }
    }

    pub fn apply_snapshot(&mut self, snap: InventorySnapshot) {
        self.slots = snap.slots;
        self.cursor = snap.cursor;
        self.selected_hotbar = snap.selected_hotbar.min((HOTBAR_SLOTS - 1) as u8);
        self.xp_total = snap.xp_total;
        self.revision = snap.revision;
    }

    pub fn apply_delta(
        &mut self,
        deltas: &[SlotDelta],
        cursor: Option<SlotStack>,
        selected_hotbar: Option<u8>,
        xp_total: u64,
        revision: u32,
    ) {
        for &d in deltas {
            let idx = d.slot as usize;
            if idx < INVENTORY_SLOTS {
                self.slots[idx] = d.stack.filter(|s| s.count > 0);
            }
        }
        self.cursor = cursor.filter(|s| s.count > 0);
        if let Some(slot) = selected_hotbar {
            self.selected_hotbar = slot.min((HOTBAR_SLOTS - 1) as u8);
        }
        self.xp_total = xp_total;
        self.revision = revision;
    }

    pub fn select_hotbar(&mut self, slot: u8) -> bool {
        let clamped = slot.min((HOTBAR_SLOTS - 1) as u8);
        if self.selected_hotbar == clamped {
            return false;
        }
        self.selected_hotbar = clamped;
        self.bump_revision();
        true
    }

    pub fn add_xp(&mut self, amount: u64) {
        if amount > 0 {
            self.xp_total = self.xp_total.saturating_add(amount);
            self.bump_revision();
        }
    }

    /// Returns `true` if at least 1 undamaged unit of `kind` can fit in any slot (`0..36`).
    /// Used by the drop pool to suppress magnet attraction when inventory is full.
    pub fn can_accept_kind(&self, kind: ItemKind, items: &ItemRegistry) -> bool {
        let max_stack = kind.max_stack(items);
        for slot in &self.slots {
            match slot {
                None => return true,
                Some(s) if s.kind == kind && s.extra.is_none() && s.count < max_stack => {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// Returns `true` if the full `count` undamaged units of `kind` fit across existing stacks and empty slots.
    /// Used by shift-craft so ingredients are never consumed when the output cannot be stored.
    pub fn can_fit_exact(&self, kind: ItemKind, count: u8, items: &ItemRegistry) -> bool {
        if count == 0 {
            return true;
        }
        let max_stack = kind.max_stack(items) as u16;
        let mut capacity: u16 = 0;
        for slot in &self.slots {
            match slot {
                None => capacity = capacity.saturating_add(max_stack),
                Some(s)
                    if s.kind == kind && s.extra.is_none() && (s.count as u16) < max_stack =>
                {
                    capacity = capacity.saturating_add(max_stack - s.count as u16);
                }
                _ => {}
            }
            if capacity >= count as u16 {
                return true;
            }
        }
        false
    }

    /// Inserts up to `count` undamaged units of `kind` (merging into partial undamaged stacks first,
    /// then empty slots, scanning hotbar `0..9` before main storage `9..36`). Returns `(leftover, deltas)`.
    pub fn insert_stack(
        &mut self,
        kind: ItemKind,
        count: u16,
        items: &ItemRegistry,
    ) -> (u16, Vec<SlotDelta>) {
        if count == 0 {
            return (0, Vec::new());
        }
        let max_stack = kind.max_stack(items);
        let mut remaining = count;
        let mut deltas = Vec::new();

        // Pass 1: top up existing undamaged partial stacks of the same ItemKind.
        for idx in 0..INVENTORY_SLOTS {
            if remaining == 0 {
                break;
            }
            if let Some(stack) = self.slots[idx].as_mut()
                && stack.kind == kind
                && stack.extra.is_none()
                && stack.count < max_stack
            {
                let space = (max_stack - stack.count) as u16;
                let add = remaining.min(space) as u8;
                stack.count += add;
                remaining -= add as u16;
                deltas.push(SlotDelta {
                    slot: idx as u8,
                    stack: Some(*stack),
                });
            }
        }

        // Pass 2: occupy empty slots.
        for idx in 0..INVENTORY_SLOTS {
            if remaining == 0 {
                break;
            }
            if self.slots[idx].is_none() {
                let add = remaining.min(max_stack as u16) as u8;
                let new_stack = Some(SlotStack {
                    kind,
                    count: add,
                    flags: 0,
                    extra: None,
                });
                self.slots[idx] = new_stack;
                remaining -= add as u16;
                deltas.push(SlotDelta {
                    slot: idx as u8,
                    stack: new_stack,
                });
            }
        }

        if !deltas.is_empty() {
            self.bump_revision();
        }
        (remaining, deltas)
    }

    /// Inserts a `SlotStack` while preserving its cold-pool `extra` handle, merging only into
    /// stacks with matching `kind` and `extra` before occupying empty slots.
    pub fn insert_slot_stack(
        &mut self,
        stack: SlotStack,
        items: &ItemRegistry,
    ) -> (u8, Vec<SlotDelta>) {
        if stack.count == 0 {
            return (0, Vec::new());
        }
        let max_stack = stack.kind.max_stack(items);
        let mut remaining = stack.count;
        let mut deltas = Vec::new();

        // Pass 1: merge only into matching kind + extra stacks.
        for idx in 0..INVENTORY_SLOTS {
            if remaining == 0 {
                break;
            }
            if let Some(dst) = self.slots[idx].as_mut()
                && dst.can_stack_with(&stack)
                && dst.count < max_stack
            {
                let add = remaining.min(max_stack - dst.count);
                dst.count += add;
                remaining -= add;
                deltas.push(SlotDelta {
                    slot: idx as u8,
                    stack: Some(*dst),
                });
            }
        }

        // Pass 2: occupy empty slots while keeping `stack.flags`/`stack.extra` intact.
        for idx in 0..INVENTORY_SLOTS {
            if remaining == 0 {
                break;
            }
            if self.slots[idx].is_none() {
                let add = remaining.min(max_stack);
                let new_stack = Some(SlotStack {
                    kind: stack.kind,
                    count: add,
                    flags: stack.flags,
                    extra: stack.extra,
                });
                self.slots[idx] = new_stack;
                remaining -= add;
                deltas.push(SlotDelta {
                    slot: idx as u8,
                    stack: new_stack,
                });
            }
        }

        if !deltas.is_empty() {
            self.bump_revision();
        }
        (remaining, deltas)
    }

    /// Consumes 1 unit from the active hotbar slot in Survival after a validated block placement.
    pub fn consume_selected_block(&mut self, expected_block: u8) -> Option<SlotDelta> {
        let idx = self.selected_hotbar as usize;
        let stack = self.slots[idx]?;
        if stack.kind != ItemKind::Block(expected_block) || stack.count == 0 {
            return None;
        }
        let next = if stack.count - 1 == 0 {
            None
        } else {
            Some(SlotStack {
                kind: stack.kind,
                count: stack.count - 1,
                flags: stack.flags,
                extra: stack.extra,
            })
        };
        self.slots[idx] = next;
        self.bump_revision();
        Some(SlotDelta {
            slot: idx as u8,
            stack: next,
        })
    }

    /// Handles a mouse/hotkey interaction on one of the 36 inventory slots.
    /// Returns `(changed, deltas)`.
    pub fn click_slot(
        &mut self,
        slot_idx: u8,
        action: SlotClickAction,
        mode: GameMode,
        items: &ItemRegistry,
    ) -> (bool, Vec<SlotDelta>) {
        if mode == GameMode::Spectator || (slot_idx as usize) >= INVENTORY_SLOTS {
            return (false, Vec::new());
        }

        let idx = slot_idx as usize;
        let prev_cursor = self.cursor;
        let mut deltas = Vec::new();

        match action {
            SlotClickAction::Left => match (self.cursor, self.slots[idx]) {
                (None, None) => {}
                (None, Some(slot_stack)) => {
                    self.cursor = Some(slot_stack);
                    self.slots[idx] = None;
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: None,
                    });
                }
                (Some(cur), None) => {
                    self.slots[idx] = Some(cur);
                    self.cursor = None;
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: Some(cur),
                    });
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.can_stack_with(&slot_stack) {
                        let max = cur.kind.max_stack(items);
                        let space = max.saturating_sub(slot_stack.count);
                        if space > 0 {
                            let add = cur.count.min(space);
                            slot_stack.count += add;
                            self.slots[idx] = Some(slot_stack);
                            self.cursor = if cur.count - add == 0 {
                                None
                            } else {
                                Some(SlotStack {
                                    kind: cur.kind,
                                    count: cur.count - add,
                                    flags: cur.flags,
                                    extra: cur.extra,
                                })
                            };
                            deltas.push(SlotDelta {
                                slot: slot_idx,
                                stack: Some(slot_stack),
                            });
                        }
                    } else {
                        self.slots[idx] = Some(cur);
                        self.cursor = Some(slot_stack);
                        deltas.push(SlotDelta {
                            slot: slot_idx,
                            stack: Some(cur),
                        });
                    }
                }
            },
            SlotClickAction::Right => match (self.cursor, self.slots[idx]) {
                (None, None) => {}
                (None, Some(slot_stack)) => {
                    // Pick up ceiling half into cursor, leave floor half in slot.
                    let take = slot_stack.count.div_ceil(2);
                    let remain = slot_stack.count - take;
                    self.cursor = if take == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: slot_stack.kind,
                            count: take,
                            flags: slot_stack.flags,
                            extra: slot_stack.extra,
                        })
                    };
                    let next_slot = if remain == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: slot_stack.kind,
                            count: remain,
                            flags: slot_stack.flags,
                            extra: slot_stack.extra,
                        })
                    };
                    self.slots[idx] = next_slot;
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: next_slot,
                    });
                }
                (Some(cur), None) => {
                    let placed = SlotStack {
                        kind: cur.kind,
                        count: 1,
                        flags: cur.flags,
                        extra: cur.extra,
                    };
                    self.slots[idx] = Some(placed);
                    self.cursor = if cur.count - 1 == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: cur.kind,
                            count: cur.count - 1,
                            flags: cur.flags,
                            extra: cur.extra,
                        })
                    };
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: Some(placed),
                    });
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.can_stack_with(&slot_stack) {
                        let max = cur.kind.max_stack(items);
                        if slot_stack.count < max {
                            slot_stack.count += 1;
                            self.slots[idx] = Some(slot_stack);
                            self.cursor = if cur.count - 1 == 0 {
                                None
                            } else {
                                Some(SlotStack {
                                    kind: cur.kind,
                                    count: cur.count - 1,
                                    flags: cur.flags,
                                    extra: cur.extra,
                                })
                            };
                            deltas.push(SlotDelta {
                                slot: slot_idx,
                                stack: Some(slot_stack),
                            });
                        }
                    } else {
                        self.slots[idx] = Some(cur);
                        self.cursor = Some(slot_stack);
                        deltas.push(SlotDelta {
                            slot: slot_idx,
                            stack: Some(cur),
                        });
                    }
                }
            },
            SlotClickAction::ShiftLeft => {
                if let Some(src) = self.slots[idx] {
                    let target_range = if idx < HOTBAR_SLOTS {
                        HOTBAR_SLOTS..INVENTORY_SLOTS
                    } else {
                        0..HOTBAR_SLOTS
                    };
                    let max = src.kind.max_stack(items);
                    let mut remaining = src.count;

                    // Merge into matching partial stacks (same kind + extra) in target section first.
                    for dst_idx in target_range.clone() {
                        if remaining == 0 {
                            break;
                        }
                        if let Some(dst) = self.slots[dst_idx].as_mut()
                            && dst.can_stack_with(&src)
                            && dst.count < max
                        {
                            let add = remaining.min(max - dst.count);
                            dst.count += add;
                            remaining -= add;
                            deltas.push(SlotDelta {
                                slot: dst_idx as u8,
                                stack: Some(*dst),
                            });
                        }
                    }

                    // Fill empty slots in target section.
                    for dst_idx in target_range {
                        if remaining == 0 {
                            break;
                        }
                        if self.slots[dst_idx].is_none() {
                            let add = remaining.min(max);
                            let next = Some(SlotStack {
                                kind: src.kind,
                                count: add,
                                flags: src.flags,
                                extra: src.extra,
                            });
                            self.slots[dst_idx] = next;
                            remaining -= add;
                            deltas.push(SlotDelta {
                                slot: dst_idx as u8,
                                stack: next,
                            });
                        }
                    }

                    if remaining != src.count {
                        let next_src = if remaining == 0 {
                            None
                        } else {
                            Some(SlotStack {
                                kind: src.kind,
                                count: remaining,
                                flags: src.flags,
                                extra: src.extra,
                            })
                        };
                        self.slots[idx] = next_src;
                        deltas.push(SlotDelta {
                            slot: slot_idx,
                            stack: next_src,
                        });
                    }
                }
            }
            SlotClickAction::Middle => {
                // Creative middle-click clones a full stack of the clicked slot onto an empty cursor.
                if mode == GameMode::Creative
                    && self.cursor.is_none()
                    && let Some(slot_stack) = self.slots[idx]
                {
                    let max = slot_stack.kind.max_stack(items);
                    self.cursor = Some(SlotStack {
                        kind: slot_stack.kind,
                        count: max,
                        flags: slot_stack.flags,
                        extra: slot_stack.extra,
                    });
                }
            }
            SlotClickAction::SwapHotbar(hotbar_idx) => {
                let hb = hotbar_idx as usize;
                if hb < HOTBAR_SLOTS && hb != idx && self.slots[hb] != self.slots[idx] {
                    self.slots.swap(idx, hb);
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: self.slots[idx],
                    });
                    deltas.push(SlotDelta {
                        slot: hotbar_idx,
                        stack: self.slots[hb],
                    });
                }
            }
        }

        let changed = !deltas.is_empty() || self.cursor != prev_cursor;
        if changed {
            self.bump_revision();
        }
        (changed, deltas)
    }

    /// Executes a Creative catalog action (caller must verify `GameMode::Creative`).
    /// Returns `(changed, deltas)`.
    pub fn creative_catalog(
        &mut self,
        action: CreativeCatalogAction,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> (bool, Vec<SlotDelta>) {
        let prev_cursor = self.cursor;

        match action {
            CreativeCatalogAction::TakeToCursor { kind, full_stack } => {
                if !kind.is_valid(blocks, items) {
                    return (false, Vec::new());
                }
                let max = kind.max_stack(items);
                match self.cursor {
                    None => {
                        self.cursor = Some(SlotStack {
                            kind,
                            count: if full_stack { max } else { 1 },
                            flags: 0,
                            extra: None,
                        });
                    }
                    Some(mut cur) if cur.kind == kind && cur.extra.is_none() => {
                        cur.count = if full_stack {
                            max
                        } else {
                            cur.count.saturating_add(1).min(max)
                        };
                        self.cursor = Some(cur);
                    }
                    Some(_) => {
                        // WHY: Clicking the Creative catalog while holding a different item
                        // deletes the cursor stack, matching Minecraft's Creative tab workflow.
                        self.cursor = None;
                    }
                }
            }
            CreativeCatalogAction::QuickMoveToInventory { kind } => {
                if !kind.is_valid(blocks, items) {
                    return (false, Vec::new());
                }
                let max = kind.max_stack(items) as u16;
                let (_, inserted) = self.insert_stack(kind, max, items);
                return (!inserted.is_empty(), inserted);
            }
            CreativeCatalogAction::TrashCursor => {
                self.cursor = None;
            }
        }

        let changed = self.cursor != prev_cursor;
        if changed {
            self.bump_revision();
        }
        (changed, Vec::new())
    }

    /// Clears all 36 slots and cursor (Creative-only convenience action).
    pub fn clear_all(&mut self) -> (bool, Vec<SlotDelta>) {
        let mut deltas = Vec::new();
        for idx in 0..INVENTORY_SLOTS {
            if self.slots[idx].is_some() {
                self.slots[idx] = None;
                deltas.push(SlotDelta {
                    slot: idx as u8,
                    stack: None,
                });
            }
        }
        let cursor_changed = self.cursor.take().is_some();
        let changed = !deltas.is_empty() || cursor_changed;
        if changed {
            self.bump_revision();
        }
        (changed, deltas)
    }

    /// Authoritative middle-click pick-block behavior for Survival & Creative.
    /// Returns `(changed, deltas, selected_changed)`.
    pub fn pick_block(
        &mut self,
        block_id: u8,
        mode: GameMode,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> (bool, Vec<SlotDelta>, bool) {
        let kind = ItemKind::Block(block_id);
        if mode == GameMode::Spectator || !kind.is_valid(blocks, items) {
            return (false, Vec::new(), false);
        }

        // 1. If the block is already on the hotbar, just select that hotbar slot.
        for hb in 0..HOTBAR_SLOTS {
            if self.slots[hb].is_some_and(|s| s.kind == kind) {
                let selected_changed = self.select_hotbar(hb as u8);
                return (selected_changed, Vec::new(), selected_changed);
            }
        }

        // 2. Survival: pull an existing stack from main storage (9..36) into hotbar.
        if mode == GameMode::Survival {
            let Some(main_idx) = (HOTBAR_SLOTS..INVENTORY_SLOTS)
                .find(|&i| self.slots[i].is_some_and(|s| s.kind == kind))
            else {
                return (false, Vec::new(), false);
            };
            let target_hb = (0..HOTBAR_SLOTS)
                .find(|&i| self.slots[i].is_none())
                .unwrap_or(self.selected_hotbar as usize);
            self.slots.swap(target_hb, main_idx);
            let selected_changed = self.selected_hotbar != target_hb as u8;
            self.selected_hotbar = target_hb as u8;
            self.bump_revision();
            let deltas = vec![
                SlotDelta {
                    slot: target_hb as u8,
                    stack: self.slots[target_hb],
                },
                SlotDelta {
                    slot: main_idx as u8,
                    stack: self.slots[main_idx],
                },
            ];
            return (true, deltas, selected_changed);
        }

        // 3. Creative: place a full stack into an empty hotbar slot (or active hotbar slot).
        let target_hb = if self.slots[self.selected_hotbar as usize].is_none() {
            self.selected_hotbar as usize
        } else {
            (0..HOTBAR_SLOTS)
                .find(|&i| self.slots[i].is_none())
                .unwrap_or(self.selected_hotbar as usize)
        };
        let stack = Some(SlotStack {
            kind,
            count: kind.max_stack(items),
            flags: 0,
            extra: None,
        });
        self.slots[target_hb] = stack;
        let selected_changed = self.selected_hotbar != target_hb as u8;
        self.selected_hotbar = target_hb as u8;
        self.bump_revision();
        let deltas = vec![SlotDelta {
            slot: target_hb as u8,
            stack,
        }];
        (true, deltas, selected_changed)
    }

    /// Removes 1 item or the whole stack from `slot_idx` to spawn a world drop (`Q` / `Ctrl+Q`).
    pub fn drop_from_slot(
        &mut self,
        slot_idx: u8,
        whole_stack: bool,
    ) -> Option<(ItemKind, u8, SlotDelta)> {
        let idx = slot_idx as usize;
        if idx >= INVENTORY_SLOTS {
            return None;
        }
        let stack = self.slots[idx]?;
        let take = if whole_stack { stack.count } else { 1 };
        let next = if stack.count - take == 0 {
            None
        } else {
            Some(SlotStack {
                kind: stack.kind,
                count: stack.count - take,
                flags: stack.flags,
                extra: stack.extra,
            })
        };
        self.slots[idx] = next;
        self.bump_revision();
        Some((
            stack.kind,
            take,
            SlotDelta {
                slot: slot_idx,
                stack: next,
            },
        ))
    }

    /// Removes 1 item or the whole stack from the held UI cursor to spawn a world drop.
    pub fn drop_cursor(&mut self, whole_stack: bool) -> Option<(ItemKind, u8)> {
        let cur = self.cursor?;
        let take = if whole_stack { cur.count } else { 1 };
        self.cursor = if cur.count - take == 0 {
            None
        } else {
            Some(SlotStack {
                kind: cur.kind,
                count: cur.count - take,
                flags: cur.flags,
                extra: cur.extra,
            })
        };
        self.bump_revision();
        Some((cur.kind, take))
    }

    /// Returns any cursor-held stack back into inventory when closing the inventory screen.
    /// Returns `(leftover_to_drop, deltas, changed)`.
    pub fn return_cursor_to_inventory(
        &mut self,
        items: &ItemRegistry,
    ) -> (Option<(ItemKind, u8)>, Vec<SlotDelta>, bool) {
        let Some(cur) = self.cursor.take() else {
            return (None, Vec::new(), false);
        };
        let (leftover, deltas) = self.insert_slot_stack(cur, items);
        if deltas.is_empty() {
            // Cursor was cleared even if nothing could be inserted into slots.
            self.bump_revision();
        }
        let drop_overflow = if leftover > 0 {
            Some((cur.kind, leftover))
        } else {
            None
        };
        (drop_overflow, deltas, true)
    }

    #[inline]
    pub(crate) fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}

/// Bridges `DropPool::tick` directly to the server's authoritative `PlayerInventory`.
pub struct InventoryPickupAdapter<'a> {
    pub inventory: &'a mut PlayerInventory,
    pub items: &'a ItemRegistry,
    pub deltas: Vec<SlotDelta>,
    pub changed: bool,
}

impl<'a> InventoryPickupAdapter<'a> {
    pub fn new(inventory: &'a mut PlayerInventory, items: &'a ItemRegistry) -> Self {
        Self {
            inventory,
            items,
            deltas: Vec::new(),
            changed: false,
        }
    }

    /// Collapses multiple writes to the same slot during a single tick into final slot states.
    pub fn take_deduped_deltas(&mut self) -> Vec<SlotDelta> {
        let mut seen = [false; INVENTORY_SLOTS];
        let mut out = Vec::new();
        for d in self.deltas.drain(..) {
            let idx = d.slot as usize;
            if idx < INVENTORY_SLOTS && !seen[idx] {
                seen[idx] = true;
                out.push(SlotDelta {
                    slot: d.slot,
                    stack: self.inventory.slot(idx),
                });
            }
        }
        out
    }
}

impl PickupReceiver for InventoryPickupAdapter<'_> {
    fn can_accept(&self, kind: DropKind) -> bool {
        match kind {
            // WHY: XP is always collected even without an active XP bar UI.
            DropKind::Xp => true,
            DropKind::Block(id) => self
                .inventory
                .can_accept_kind(ItemKind::Block(id), self.items),
            DropKind::Item(id) => self
                .inventory
                .can_accept_kind(ItemKind::Item(id), self.items),
        }
    }

    fn on_pickup(&mut self, kind: DropKind, count: u16) -> u16 {
        match kind {
            DropKind::Xp => {
                self.inventory.add_xp(count as u64);
                self.changed = true;
                0
            }
            DropKind::Block(_) | DropKind::Item(_) => {
                let Some(item_kind) = ItemKind::from_drop_kind(kind) else {
                    return count;
                };
                let (leftover, deltas) = self.inventory.insert_stack(item_kind, count, self.items);
                if !deltas.is_empty() {
                    self.deltas.extend(deltas);
                    self.changed = true;
                }
                leftover
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ITEMS_JSON_PATH;
    use std::path::PathBuf;

    fn load_items() -> ItemRegistry {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(ITEMS_JSON_PATH);
        ItemRegistry::load_from_file(path)
    }

    #[test]
    fn slot_stack_durability_wear_and_breaking() {
        assert_eq!(std::mem::size_of::<SlotStack>(), 8);
        let items = load_items();
        let mut pools = crate::WorldColdPools::new();
        let gold_pick = ItemKind::Item(items.id_by_name("golden_pickaxe").unwrap());
        let stack = SlotStack::new(gold_pick, 1).unwrap();

        assert_eq!(stack.extra, None);
        assert_eq!(pools.durability.len(), 0);
        assert_eq!(stack.damage(&pools), 0);
        assert!(!stack.is_damaged());
        assert_eq!(stack.durability_fraction(&pools, &items), Some(1.0));

        let half = stack.apply_wear(&mut pools, 16, &items).unwrap();
        assert!(half.is_damaged());
        assert_eq!(pools.durability.len(), 1);
        assert_eq!(half.damage(&pools), 16);
        let frac = half.durability_fraction(&pools, &items).unwrap();
        assert!((frac - 0.5).abs() < 1e-6);

        let almost_broken = half.apply_wear(&mut pools, 15, &items).unwrap();
        assert_eq!(almost_broken.damage(&pools), 31);
        assert!(almost_broken.apply_wear(&mut pools, 1, &items).is_none());
        // Breaking frees the cold-pool durability handle automatically.
        assert_eq!(pools.durability.len(), 0);

        // Non-durable items remain undamaged, unallocated, and never break on wear.
        let stone = SlotStack::new(ItemKind::Block(BLOCK_STONE), 8).unwrap();
        assert_eq!(stone.durability_fraction(&pools, &items), None);
        assert_eq!(stone.apply_wear(&mut pools, 10, &items), Some(stone));
        assert_eq!(pools.durability.len(), 0);
    }

    #[test]
    fn damaged_items_do_not_stack_with_differently_damaged_items() {
        let items = load_items();
        let mut pools = crate::WorldColdPools::new();
        let iron_pick = ItemKind::Item(items.id_by_name("iron_pickaxe").unwrap());
        let coal = ItemKind::Item(items.id_by_name("coal").unwrap());

        let fresh_pick = SlotStack::new(iron_pick, 1).unwrap();
        let worn_pick = SlotStack::with_damage(&mut pools, iron_pick, 1, 25).unwrap();
        let heavier_worn_pick = SlotStack::with_damage(&mut pools, iron_pick, 1, 100).unwrap();

        assert!(!fresh_pick.can_stack_with(&worn_pick));
        assert!(!worn_pick.can_stack_with(&heavier_worn_pick));

        // Left-clicking a worn pickaxe onto a fresh pickaxe swaps them while preserving handle.
        let mut inv = PlayerInventory::new();
        inv.set_slot(0, Some(fresh_pick));
        inv.set_cursor(Some(worn_pick));
        let (changed, _) = inv.click_slot(0, SlotClickAction::Left, GameMode::Survival, &items);
        assert!(changed);
        assert_eq!(inv.slot(0), Some(worn_pick));
        assert_eq!(inv.cursor(), Some(fresh_pick));

        // Returning a damaged cursor item to inventory keeps its cold-pool handle intact.
        inv.set_cursor(Some(heavier_worn_pick));
        let (overflow, _, returned) = inv.return_cursor_to_inventory(&items);
        assert!(returned);
        assert!(overflow.is_none());
        assert_eq!(inv.slot(1), Some(heavier_worn_pick));

        // Even for stackable items, undamaged inserts do not merge into a damaged stack.
        let mut inv2 = PlayerInventory::new();
        let damaged_coal = SlotStack::with_damage(&mut pools, coal, 4, 2).unwrap();
        inv2.set_slot(0, Some(damaged_coal));
        let (leftover, _) = inv2.insert_stack(coal, 3, &items);
        assert_eq!(leftover, 0);
        assert_eq!(inv2.slot(0), Some(damaged_coal));
        assert_eq!(inv2.slot(1), SlotStack::new(coal, 3));
    }
}
