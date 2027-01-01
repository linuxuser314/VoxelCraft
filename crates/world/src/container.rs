use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::{
    BLOCK_AIR, BlockInteraction, BlockRegistry, ContainerSlot, DragDistributeMode, GameMode,
    HOTBAR_SLOTS, INVENTORY_SLOTS, ItemKind, ItemRegistry, PlayerInventory, SlotClickAction,
    SlotDelta, SlotStack, dedup_slot_deltas,
};

pub const SMELTING_JSON_PATH: &str = "assets/smelting.json";

/// Standard furnace cook time in 20 TPS server ticks (10.0 seconds per item).
pub const FURNACE_SMELT_TICKS: u16 = 200;

/// Furnace slot indices.
pub const FURNACE_SLOT_INPUT: usize = 0;
pub const FURNACE_SLOT_FUEL: usize = 1;
pub const FURNACE_SLOT_OUTPUT: usize = 2;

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

fn default_smelt_count() -> u8 {
    1
}

fn default_cook_ticks() -> u16 {
    FURNACE_SMELT_TICKS
}

fn default_smelt_xp() -> u16 {
    1
}

#[derive(Debug, Deserialize)]
struct RawSmeltingFile {
    #[serde(default)]
    tags: HashMap<String, Vec<String>>,
    #[serde(default)]
    recipes: Vec<RawSmeltRecipeDef>,
    #[serde(default)]
    fuels: Vec<RawFuelDef>,
}

#[derive(Debug, Deserialize)]
struct RawSmeltRecipeDef {
    input: String,
    output: String,
    #[serde(default = "default_smelt_count")]
    count: u8,
    #[serde(default = "default_cook_ticks")]
    cook_ticks: u16,
    #[serde(default = "default_smelt_xp")]
    xp: u16,
}

#[derive(Debug, Deserialize)]
struct RawFuelDef {
    item: String,
    burn_ticks: u16,
    #[serde(default)]
    remainder: Option<String>,
}

fn parse_smelt_item_kind(
    spec: &str,
    blocks: &BlockRegistry,
    items: &ItemRegistry,
) -> Option<ItemKind> {
    let (prefix, name) = spec.split_once(':')?;
    match prefix {
        "block" => {
            let id = blocks.id_by_name(name)?;
            (id != BLOCK_AIR).then_some(ItemKind::Block(id))
        }
        "item" => items.id_by_name(name).map(ItemKind::Item),
        _ => None,
    }
}

fn expand_smelt_spec(
    spec: &str,
    tags: &HashMap<String, Vec<ItemKind>>,
    blocks: &BlockRegistry,
    items: &ItemRegistry,
) -> Option<Vec<ItemKind>> {
    if let Some(tag_name) = spec.strip_prefix('#') {
        tags.get(tag_name).cloned()
    } else {
        parse_smelt_item_kind(spec, blocks, items).map(|kind| vec![kind])
    }
}

/// Single smelting conversion rule resolved to concrete `ItemKind` IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmeltRecipe {
    pub output: SlotStack,
    pub cook_ticks: u16,
    pub xp: u16,
}

/// Data-driven smelting & fuel lookup table loaded from `assets/smelting.json`.
#[derive(Clone, Debug, Default)]
pub struct SmeltingTable {
    recipes: FxHashMap<ItemKind, SmeltRecipe>,
    fuels: FxHashMap<ItemKind, u16>,
    fuel_remainders: FxHashMap<ItemKind, ItemKind>,
    // KEEP: Cached registry lookups for workstation smart-routing (EnchantingTable / BrewingStand).
    lapis_lazuli: Option<ItemKind>,
    blaze_powder: Option<ItemKind>,
}

impl SmeltingTable {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_entries(
        recipes: impl IntoIterator<Item = (ItemKind, SmeltRecipe)>,
        fuels: impl IntoIterator<Item = (ItemKind, u16)>,
        lava_bucket: Option<ItemKind>,
        empty_bucket: Option<ItemKind>,
    ) -> Self {
        let mut fuel_remainders = FxHashMap::default();
        if let (Some(lava), Some(empty)) = (lava_bucket, empty_bucket) {
            fuel_remainders.insert(lava, empty);
        }
        Self {
            recipes: recipes.into_iter().collect(),
            fuels: fuels.into_iter().collect(),
            fuel_remainders,
            lapis_lazuli: None,
            blaze_powder: None,
        }
    }

    /// Loads smelting recipes and fuel burn durations from `assets/smelting.json`.
    pub fn load_from_file<P: AsRef<Path>>(
        path: P,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> Self {
        let path = path.as_ref();
        let raw = fs::read_to_string(path).unwrap_or_else(|e| {
            panic!(
                "Required smelting registry file '{}' could not be read: {e}",
                path.display()
            )
        });
        let parsed: RawSmeltingFile = serde_json::from_str(&raw).unwrap_or_else(|e| {
            panic!(
                "Failed to parse smelting registry JSON '{}': {e}",
                path.display()
            )
        });

        let mut resolved_tags: HashMap<String, Vec<ItemKind>> = HashMap::new();
        for (tag_name, entries) in &parsed.tags {
            assert!(
                !entries.is_empty(),
                "Smelting tag '#{tag_name}' in '{}' must not be empty",
                path.display()
            );
            let mut kinds = Vec::with_capacity(entries.len());
            for entry in entries {
                let kind = parse_smelt_item_kind(entry, blocks, items).unwrap_or_else(|| {
                    panic!(
                        "Unknown block/item '{entry}' in smelting tag '#{tag_name}' in '{}'",
                        path.display()
                    )
                });
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            resolved_tags.insert(tag_name.clone(), kinds);
        }

        let mut table = Self {
            recipes: FxHashMap::default(),
            fuels: FxHashMap::default(),
            fuel_remainders: FxHashMap::default(),
            lapis_lazuli: items.id_by_name("lapis_lazuli").map(ItemKind::Item),
            blaze_powder: items.id_by_name("blaze_powder").map(ItemKind::Item),
        };

        for raw_recipe in &parsed.recipes {
            let output_kind =
                parse_smelt_item_kind(&raw_recipe.output, blocks, items).unwrap_or_else(|| {
                    panic!(
                        "Unknown smelting output '{}' in '{}'",
                        raw_recipe.output,
                        path.display()
                    )
                });
            let max_stack = output_kind.max_stack(items);
            assert!(
                raw_recipe.count >= 1 && raw_recipe.count <= max_stack,
                "Invalid smelting output count {} (max {max_stack}) for '{}' in '{}'",
                raw_recipe.count,
                raw_recipe.output,
                path.display()
            );
            assert!(
                raw_recipe.cook_ticks >= 1,
                "Smelting recipe '{}' -> '{}' in '{}' must have cook_ticks >= 1",
                raw_recipe.input,
                raw_recipe.output,
                path.display()
            );

            let recipe = SmeltRecipe {
                output: SlotStack {
                    kind: output_kind,
                    count: raw_recipe.count,
                },
                cook_ticks: raw_recipe.cook_ticks,
                xp: raw_recipe.xp,
            };

            let inputs = expand_smelt_spec(&raw_recipe.input, &resolved_tags, blocks, items)
                .unwrap_or_else(|| {
                    panic!(
                        "Unknown smelting input '{}' in '{}'",
                        raw_recipe.input,
                        path.display()
                    )
                });
            for input in inputs {
                // WHY: Reject duplicate inputs eagerly so conflicting JSON entries never silently shadow each other.
                let prev = table.recipes.insert(input, recipe);
                assert!(
                    prev.is_none(),
                    "Duplicate smelting input '{}' ({:?}) in '{}'",
                    raw_recipe.input,
                    input,
                    path.display()
                );
            }
        }

        for raw_fuel in &parsed.fuels {
            assert!(
                raw_fuel.burn_ticks >= 1,
                "Fuel '{}' in '{}' must have burn_ticks >= 1",
                raw_fuel.item,
                path.display()
            );
            let remainder = raw_fuel.remainder.as_deref().map(|spec| {
                parse_smelt_item_kind(spec, blocks, items).unwrap_or_else(|| {
                    panic!(
                        "Unknown fuel remainder '{spec}' for '{}' in '{}'",
                        raw_fuel.item,
                        path.display()
                    )
                })
            });

            let fuel_kinds = expand_smelt_spec(&raw_fuel.item, &resolved_tags, blocks, items)
                .unwrap_or_else(|| {
                    panic!(
                        "Unknown fuel item '{}' in '{}'",
                        raw_fuel.item,
                        path.display()
                    )
                });
            for kind in fuel_kinds {
                let prev = table.fuels.insert(kind, raw_fuel.burn_ticks);
                assert!(
                    prev.is_none(),
                    "Duplicate fuel entry '{}' ({:?}) in '{}'",
                    raw_fuel.item,
                    kind,
                    path.display()
                );
                if let Some(rem) = remainder {
                    table.fuel_remainders.insert(kind, rem);
                }
            }
        }

        table
    }

    #[inline]
    pub fn recipe(&self, input: ItemKind) -> Option<SmeltRecipe> {
        self.recipes.get(&input).copied()
    }

    #[inline]
    pub fn fuel_ticks(&self, fuel: ItemKind) -> u16 {
        self.fuels.get(&fuel).copied().unwrap_or(0)
    }

    #[inline]
    pub fn is_fuel(&self, fuel: ItemKind) -> bool {
        self.fuel_ticks(fuel) > 0
    }

    /// Returns the leftover container item when a fuel is consumed (e.g. `lava_bucket` -> `bucket`).
    #[inline]
    pub fn fuel_remainder(&self, fuel: ItemKind) -> Option<ItemKind> {
        self.fuel_remainders.get(&fuel).copied()
    }

    #[inline]
    pub fn lapis_lazuli(&self) -> Option<ItemKind> {
        self.lapis_lazuli
    }

    #[inline]
    pub fn blaze_powder(&self) -> Option<ItemKind> {
        self.blaze_powder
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
    burn_remaining: u16,
    burn_total: u16,
    smelt_progress: u16,
    smelt_total: u16,
    stored_xp: u32,
}

impl ContainerData {
    pub fn new(kind: ContainerKind) -> Self {
        Self {
            kind,
            slots: vec![None; kind.slot_count()],
            burn_remaining: 0,
            burn_total: 0,
            smelt_progress: 0,
            smelt_total: FURNACE_SMELT_TICKS,
            stored_xp: 0,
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
        self.stored_xp
    }

    pub fn meta(&self) -> ContainerMeta {
        match self.kind {
            ContainerKind::Furnace => ContainerMeta::Furnace {
                burn_remaining: self.burn_remaining,
                burn_total: self.burn_total,
                smelt_progress: self.smelt_progress,
                smelt_total: self.smelt_total,
                stored_xp: self.stored_xp,
            },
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
        let xp = std::mem::take(&mut self.stored_xp);
        self.burn_remaining = 0;
        self.burn_total = 0;
        self.smelt_progress = 0;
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
                let (leftover, deltas) =
                    inventory.insert_stack(stack.kind, stack.count as u16, items);
                raw_deltas.extend(deltas);
                if leftover > 0 {
                    overflow.push((stack.kind, leftover.min(u8::MAX as u16) as u8));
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
                            Some(mut cur) if cur.kind == out.kind => {
                                let max = cur.kind.max_stack(items);
                                let space = max.saturating_sub(cur.count);
                                if space > 0 {
                                    let take = out.count.min(space);
                                    cur.count += take;
                                    self.slots[idx] = SlotStack::new(out.kind, out.count - take);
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
                        let (leftover, deltas) =
                            inventory.insert_stack(out.kind, out.count as u16, items);
                        if !deltas.is_empty() {
                            self.slots[idx] = SlotStack::new(out.kind, leftover as u8);
                            res.inventory_deltas = deltas;
                            res.inventory_changed = true;
                            took_from_output = true;
                        }
                    }
                }
                SlotClickAction::SwapHotbar(hotbar_idx) => {
                    let hb = hotbar_idx as usize;
                    if hb < HOTBAR_SLOTS && inventory.slot(hb).is_none() {
                        if let Some(out) = prev_slot {
                            self.slots[idx] = None;
                            if let Some(delta) = inventory.set_slot(hb, Some(out)) {
                                res.inventory_deltas.push(delta);
                                res.inventory_changed = true;
                                took_from_output = true;
                            }
                        }
                    }
                }
                SlotClickAction::Middle => {
                    if mode == GameMode::Creative && prev_cursor.is_none() {
                        if let Some(out) = prev_slot {
                            inventory.set_cursor(Some(SlotStack {
                                kind: out.kind,
                                count: out.kind.max_stack(items),
                            }));
                        }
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
                        if cur.kind == slot_stack.kind {
                            if can_place(cur.kind) {
                                let max = cur.kind.max_stack(items);
                                let space = max.saturating_sub(slot_stack.count);
                                if space > 0 {
                                    let add = cur.count.min(space);
                                    slot_stack.count += add;
                                    self.slots[idx] = Some(slot_stack);
                                    inventory.set_cursor(SlotStack::new(cur.kind, cur.count - add));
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
                        self.slots[idx] = SlotStack::new(slot_stack.kind, remain);
                        inventory.set_cursor(SlotStack::new(slot_stack.kind, take));
                    }
                    (Some(cur), None) => {
                        if can_place(cur.kind) {
                            self.slots[idx] = Some(SlotStack {
                                kind: cur.kind,
                                count: 1,
                            });
                            inventory.set_cursor(SlotStack::new(cur.kind, cur.count - 1));
                        }
                    }
                    (Some(cur), Some(mut slot_stack)) => {
                        if cur.kind == slot_stack.kind {
                            if can_place(cur.kind) {
                                let max = cur.kind.max_stack(items);
                                if slot_stack.count < max {
                                    slot_stack.count += 1;
                                    self.slots[idx] = Some(slot_stack);
                                    inventory.set_cursor(SlotStack::new(cur.kind, cur.count - 1));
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
                        let (leftover, deltas) =
                            inventory.insert_stack(src.kind, src.count as u16, items);
                        if !deltas.is_empty() {
                            self.slots[idx] = SlotStack::new(src.kind, leftover as u8);
                            res.inventory_deltas = deltas;
                            res.inventory_changed = true;
                        }
                    }
                }
                SlotClickAction::Middle => {
                    if mode == GameMode::Creative && prev_cursor.is_none() {
                        if let Some(slot_stack) = prev_slot {
                            let max = slot_stack.kind.max_stack(items);
                            inventory.set_cursor(Some(SlotStack {
                                kind: slot_stack.kind,
                                count: max,
                            }));
                        }
                    }
                }
                SlotClickAction::SwapHotbar(hotbar_idx) => {
                    let hb = hotbar_idx as usize;
                    if hb < HOTBAR_SLOTS {
                        let hb_stack = inventory.slot(hb);
                        let allowed = hb_stack.map_or(true, |s| can_place(s.kind));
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

        if took_from_output && self.kind == ContainerKind::Furnace && self.stored_xp > 0 {
            let xp = std::mem::take(&mut self.stored_xp);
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
                self.smelt_progress = 0;
            }
            res.container_changed = true;
        }

        if inventory.cursor() != prev_cursor {
            res.inventory_changed = true;
        }

        res
    }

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
            if let Some(dst) = self.slots[idx].as_mut() {
                if dst.kind == src.kind && dst.count < max_stack {
                    let add = remaining.min(max_stack - dst.count);
                    dst.count += add;
                    remaining -= add;
                    res.container_changed = true;
                }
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
                self.slots[idx] = Some(SlotStack {
                    kind: src.kind,
                    count: add,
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
            let next_stack = Some(SlotStack {
                kind: cursor.kind,
                count: current_count + add,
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

    /// Advances this container by one fixed 20 TPS server tick; returns `true` if state changed.
    pub fn tick_one(&mut self, smelting: &SmeltingTable, items: &ItemRegistry) -> bool {
        if self.kind != ContainerKind::Furnace {
            return false;
        }

        let prev_burn = self.burn_remaining;
        let prev_burn_total = self.burn_total;
        let prev_smelt = self.smelt_progress;
        let prev_xp = self.stored_xp;
        let mut slots_changed = false;

        if self.burn_remaining > 0 {
            self.burn_remaining -= 1;
        }

        let active_recipe = self.slots[FURNACE_SLOT_INPUT]
            .and_then(|inp| smelting.recipe(inp.kind))
            .filter(|recipe| can_output_accept(self.slots[FURNACE_SLOT_OUTPUT], recipe.output, items));

        // Ignite next fuel item if unlit and there is a valid smeltable item with output room.
        if self.burn_remaining == 0 {
            if active_recipe.is_some() {
                if let Some(fuel_stack) = self.slots[FURNACE_SLOT_FUEL] {
                    let burn_ticks = smelting.fuel_ticks(fuel_stack.kind);
                    if burn_ticks > 0 {
                        self.burn_remaining = burn_ticks;
                        self.burn_total = burn_ticks;
                        if fuel_stack.count == 1 {
                            self.slots[FURNACE_SLOT_FUEL] = smelting
                                .fuel_remainder(fuel_stack.kind)
                                .map(|kind| SlotStack { kind, count: 1 });
                        } else {
                            self.slots[FURNACE_SLOT_FUEL] =
                                SlotStack::new(fuel_stack.kind, fuel_stack.count - 1);
                        }
                        slots_changed = true;
                    }
                }
            }
            if self.burn_remaining == 0 {
                self.burn_total = 0;
            }
        }

        match active_recipe {
            Some(recipe) if self.burn_remaining > 0 => {
                self.smelt_total = recipe.cook_ticks.max(1);
                self.smelt_progress = self.smelt_progress.saturating_add(1);
                if self.smelt_progress >= self.smelt_total {
                    self.smelt_progress = 0;
                    // Consume 1 input item.
                    if let Some(inp) = self.slots[FURNACE_SLOT_INPUT] {
                        self.slots[FURNACE_SLOT_INPUT] = SlotStack::new(inp.kind, inp.count - 1);
                    }
                    // Merge into output slot.
                    self.slots[FURNACE_SLOT_OUTPUT] = match self.slots[FURNACE_SLOT_OUTPUT] {
                        None => Some(recipe.output),
                        Some(mut out) => {
                            out.count = out.count.saturating_add(recipe.output.count);
                            Some(out)
                        }
                    };
                    self.stored_xp = self.stored_xp.saturating_add(recipe.xp as u32);
                    slots_changed = true;
                }
            }
            Some(_) => {
                // Fuel expired mid-smelt: cool down at 2x speed (matches Minecraft).
                self.smelt_progress = self.smelt_progress.saturating_sub(2);
            }
            None => {
                self.smelt_progress = 0;
            }
        }

        slots_changed
            || self.burn_remaining != prev_burn
            || self.burn_total != prev_burn_total
            || self.smelt_progress != prev_smelt
            || self.stored_xp != prev_xp
    }
}

fn can_output_accept(
    current: Option<SlotStack>,
    produced: SlotStack,
    items: &ItemRegistry,
) -> bool {
    match current {
        None => true,
        Some(existing) => {
            existing.kind == produced.kind
                && (existing.count as u16) + (produced.count as u16)
                    <= produced.kind.max_stack(items) as u16
        }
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
            },
        ));
        remaining -= add;
    }

    (remaining, projected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BLOCK_COBBLESTONE, BLOCK_STONE};

    const ITEM_COAL: ItemKind = ItemKind::Item(1);
    const ITEM_RAW_IRON: ItemKind = ItemKind::Item(2);
    const ITEM_IRON_INGOT: ItemKind = ItemKind::Item(9);
    const ITEM_BUCKET: ItemKind = ItemKind::Item(91);
    const ITEM_LAVA_BUCKET: ItemKind = ItemKind::Item(93);

    fn test_smelting() -> SmeltingTable {
        SmeltingTable::from_entries(
            [
                (
                    ITEM_RAW_IRON,
                    SmeltRecipe {
                        output: SlotStack {
                            kind: ITEM_IRON_INGOT,
                            count: 1,
                        },
                        cook_ticks: 200,
                        xp: 2,
                    },
                ),
                (
                    ItemKind::Block(BLOCK_COBBLESTONE),
                    SmeltRecipe {
                        output: SlotStack {
                            kind: ItemKind::Block(BLOCK_STONE),
                            count: 1,
                        },
                        cook_ticks: 200,
                        xp: 1,
                    },
                ),
            ],
            [(ITEM_COAL, 1600), (ITEM_LAVA_BUCKET, 20_000)],
            Some(ITEM_LAVA_BUCKET),
            Some(ITEM_BUCKET),
        )
    }

    #[test]
    fn chest_shift_and_drag_conserve_items() {
        let items = ItemRegistry::empty();
        let smelting = test_smelting();
        let mut inv = PlayerInventory::new();
        let mut chest = ContainerData::new(ContainerKind::Chest);

        inv.set_slot(
            0,
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_COBBLESTONE),
                count: 12,
            }),
        );

        let (moved, res) = chest.quick_insert_from_player(
            0,
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );
        assert!(moved && res.container_changed && res.inventory_changed);
        assert_eq!(inv.slot(0), None);
        assert_eq!(chest.slot(0).map(|s| s.count), Some(12));

        // Drag-split 10 cobblestone across chest slots 1, 2, 3 -> 3 each, 1 left on cursor.
        inv.set_cursor(Some(SlotStack {
            kind: ItemKind::Block(BLOCK_COBBLESTONE),
            count: 10,
        }));
        let res = chest.apply_drag_distribute(
            DragDistributeMode::EvenSplit,
            &[
                ContainerSlot::Container(1),
                ContainerSlot::Container(2),
                ContainerSlot::Container(3),
            ],
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );
        assert!(res.container_changed && res.inventory_changed);
        assert_eq!(chest.slot(1).map(|s| s.count), Some(3));
        assert_eq!(chest.slot(2).map(|s| s.count), Some(3));
        assert_eq!(chest.slot(3).map(|s| s.count), Some(3));
        assert_eq!(inv.cursor().map(|s| s.count), Some(1));
    }

    #[test]
    fn furnace_smelts_consumes_fuel_and_awards_xp_on_take() {
        let items = ItemRegistry::empty();
        let smelting = test_smelting();
        let mut inv = PlayerInventory::new();
        let mut furnace = ContainerData::new(ContainerKind::Furnace);

        inv.set_slot(
            0,
            Some(SlotStack {
                kind: ITEM_RAW_IRON,
                count: 2,
            }),
        );
        inv.set_slot(
            1,
            Some(SlotStack {
                kind: ITEM_COAL,
                count: 1,
            }),
        );

        let (m1, _) = furnace.quick_insert_from_player(0, &mut inv, GameMode::Survival, &items, &smelting);
        let (m2, _) = furnace.quick_insert_from_player(1, &mut inv, GameMode::Survival, &items, &smelting);
        assert!(m1 && m2);

        // Run 400 ticks (2 full smelts at 200 ticks each).
        for _ in 0..400 {
            furnace.tick_one(&smelting, &items);
        }

        assert_eq!(furnace.slot(FURNACE_SLOT_INPUT), None);
        assert_eq!(furnace.slot(FURNACE_SLOT_FUEL), None);
        assert_eq!(
            furnace.slot(FURNACE_SLOT_OUTPUT),
            Some(SlotStack {
                kind: ITEM_IRON_INGOT,
                count: 2,
            })
        );
        assert_eq!(furnace.stored_xp(), 4);

        // Taking the output awards stored XP to the player.
        let res = furnace.click_slot(
            FURNACE_SLOT_OUTPUT as u8,
            SlotClickAction::ShiftLeft,
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );
        assert!(res.container_changed && res.inventory_changed);
        assert_eq!(furnace.stored_xp(), 0);
        assert_eq!(inv.xp_total(), 4);
        assert_eq!(
            inv.slot(0),
            Some(SlotStack {
                kind: ITEM_IRON_INGOT,
                count: 2,
            })
        );
    }

    #[test]
    fn furnace_lava_bucket_returns_empty_bucket_and_blocks_invalid_slots() {
        let items = ItemRegistry::empty();
        let smelting = test_smelting();
        let mut inv = PlayerInventory::new();
        let mut furnace = ContainerData::new(ContainerKind::Furnace);

        // Non-fuel rejected from fuel slot.
        inv.set_cursor(Some(SlotStack {
            kind: ITEM_RAW_IRON,
            count: 1,
        }));
        let res = furnace.click_slot(
            FURNACE_SLOT_FUEL as u8,
            SlotClickAction::Left,
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );
        assert!(!res.container_changed);

        // Output slot rejects placement.
        let res = furnace.click_slot(
            FURNACE_SLOT_OUTPUT as u8,
            SlotClickAction::Left,
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );
        assert!(!res.container_changed);

        // Place raw iron into input and lava bucket into fuel.
        furnace.click_slot(
            FURNACE_SLOT_INPUT as u8,
            SlotClickAction::Left,
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );
        inv.set_cursor(Some(SlotStack {
            kind: ITEM_LAVA_BUCKET,
            count: 1,
        }));
        furnace.click_slot(
            FURNACE_SLOT_FUEL as u8,
            SlotClickAction::Left,
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );

        furnace.tick_one(&smelting, &items);
        assert_eq!(
            furnace.slot(FURNACE_SLOT_FUEL),
            Some(SlotStack {
                kind: ITEM_BUCKET,
                count: 1,
            })
        );
    }

    #[test]
    fn transient_container_returns_items_on_clear() {
        let items = ItemRegistry::empty();
        let smelting = test_smelting();
        let mut inv = PlayerInventory::new();
        let mut table = ContainerData::new(ContainerKind::EnchantingTable);

        inv.set_cursor(Some(SlotStack {
            kind: ItemKind::Block(BLOCK_COBBLESTONE),
            count: 5,
        }));
        table.click_slot(
            ENCHANT_SLOT_TARGET as u8,
            SlotClickAction::Left,
            &mut inv,
            GameMode::Survival,
            &items,
            &smelting,
        );
        assert_eq!(table.slot(ENCHANT_SLOT_TARGET).map(|s| s.count), Some(5));

        let (overflow, deltas, changed) = table.clear_into_inventory(&mut inv, &items);
        assert!(overflow.is_empty() && !deltas.is_empty() && changed);
        assert_eq!(table.slot(ENCHANT_SLOT_TARGET), None);
        assert_eq!(inv.slot(0).map(|s| s.count), Some(5));
    }

    #[test]
    fn assets_smelting_json_loads_cleanly() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let blocks = BlockRegistry::load_from_file(root.join(crate::BLOCKS_JSON_PATH));
        let items = ItemRegistry::load_from_file(root.join(crate::ITEMS_JSON_PATH));
        let smelting =
            SmeltingTable::load_from_file(root.join(SMELTING_JSON_PATH), &blocks, &items);

        let raw_iron = ItemKind::Item(items.id_by_name("raw_iron").unwrap());
        let iron_ingot = ItemKind::Item(items.id_by_name("iron_ingot").unwrap());
        let lava_bucket = ItemKind::Item(items.id_by_name("lava_bucket").unwrap());
        let bucket = ItemKind::Item(items.id_by_name("bucket").unwrap());
        let oak_log = ItemKind::Block(blocks.id_by_name("oak_log").unwrap());
        let charcoal = ItemKind::Item(items.id_by_name("charcoal").unwrap());

        assert_eq!(smelting.recipe(raw_iron).map(|r| r.output.kind), Some(iron_ingot));
        assert_eq!(smelting.recipe(oak_log).map(|r| r.output.kind), Some(charcoal));
        assert_eq!(smelting.fuel_ticks(lava_bucket), 20_000);
        assert_eq!(smelting.fuel_remainder(lava_bucket), Some(bucket));
        assert!(smelting.lapis_lazuli().is_some());
        assert!(smelting.blaze_powder().is_some());
    }
}

