use rustc_hash::FxHashMap;

use crate::{
    BLOCK_AIR, ITEM_ROM, ItemKind, RomId, SLUG_INDEX, SMELTING_FUELS, SMELTING_RECIPES, SlotStack,
    lookup_slug,
};

fn rom_id_to_item_kind(rom_id: RomId) -> Option<ItemKind> {
    if let Some(item_idx) = rom_id.item_index() {
        let entry = ITEM_ROM.get(item_idx)?;
        if let Some(block_id) = entry.places_block {
            u8::try_from(block_id.0)
                .ok()
                .filter(|&id| id != BLOCK_AIR)
                .map(ItemKind::Block)
        } else {
            Some(ItemKind::Item(rom_id.0))
        }
    } else if let Some(block_idx) = rom_id.block_index() {
        u8::try_from(block_idx)
            .ok()
            .filter(|&id| id != BLOCK_AIR)
            .map(ItemKind::Block)
    } else {
        None
    }
}

/// Single smelting conversion rule resolved to concrete `ItemKind` IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmeltRecipe {
    pub output: SlotStack,
    pub cook_ticks: u16,
    pub xp: u16,
}

/// Alias matching the Seam 3.1 registry naming while preserving existing `SmeltingTable` callers.
pub type SmeltingRegistry = SmeltingTable;

/// Data-driven smelting & fuel lookup table backed by `.rodata` (`SMELTING_ROM`) by default,
/// with optional `assets/smelting.json` override on non-wasm32 targets.
#[derive(Clone, Debug)]
pub struct SmeltingTable {
    recipes: FxHashMap<ItemKind, SmeltRecipe>,
    fuels: FxHashMap<ItemKind, u16>,
    fuel_remainders: FxHashMap<ItemKind, ItemKind>,
    // KEEP: Cached registry lookups for workstation smart-routing (EnchantingTable / BrewingStand).
    lapis_lazuli: Option<ItemKind>,
    blaze_powder: Option<ItemKind>,
    is_rom: bool,
}

impl Default for SmeltingTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SmeltingTable {
    /// Constructs a zero-`fs`, O(1) smelting registry backed directly by `.rodata`
    /// (`defs::SMELTING_RECIPES` and `defs::SMELTING_FUELS`).
    pub fn new() -> Self {
        Self {
            recipes: FxHashMap::default(),
            fuels: FxHashMap::default(),
            fuel_remainders: FxHashMap::default(),
            lapis_lazuli: lookup_slug(SLUG_INDEX, "lapis_lazuli").and_then(rom_id_to_item_kind),
            blaze_powder: lookup_slug(SLUG_INDEX, "blaze_powder").and_then(rom_id_to_item_kind),
            is_rom: true,
        }
    }

    pub fn empty() -> Self {
        Self {
            recipes: FxHashMap::default(),
            fuels: FxHashMap::default(),
            fuel_remainders: FxHashMap::default(),
            lapis_lazuli: None,
            blaze_powder: None,
            is_rom: false,
        }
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
            is_rom: false,
        }
    }

    #[inline]
    pub fn recipe(&self, input: ItemKind) -> Option<SmeltRecipe> {
        if self.is_rom {
            return SMELTING_RECIPES.iter().find_map(|r| {
                if r.input != input {
                    return None;
                }
                Some(SmeltRecipe {
                    output: SlotStack {
                        kind: r.output,
                        count: r.count,
                        flags: 0,
                        extra: None,
                    },
                    cook_ticks: r.cook_ticks,
                    xp: r.xp,
                })
            });
        }
        self.recipes.get(&input).copied()
    }

    #[inline]
    pub fn fuel_ticks(&self, fuel: ItemKind) -> u16 {
        if self.is_rom {
            return SMELTING_FUELS
                .iter()
                .find_map(|f| (f.item == fuel).then_some(f.burn_ticks))
                .unwrap_or(0);
        }
        self.fuels.get(&fuel).copied().unwrap_or(0)
    }

    #[inline]
    pub fn is_fuel(&self, fuel: ItemKind) -> bool {
        self.fuel_ticks(fuel) > 0
    }

    /// Returns the leftover container item when a fuel is consumed (e.g. `lava_bucket` -> `bucket`).
    #[inline]
    pub fn fuel_remainder(&self, fuel: ItemKind) -> Option<ItemKind> {
        if self.is_rom {
            return SMELTING_FUELS
                .iter()
                .find_map(|f| (f.item == fuel).then_some(f.remainder))
                .flatten();
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BLOCK_COBBLESTONE, BLOCK_OAK_LOG, BLOCK_STONE, ItemRegistry};

    #[test]
    fn rom_smelting_registry_zero_fs_lookups() {
        let items = ItemRegistry::default();
        let table = SmeltingRegistry::default();

        let raw_iron = ItemKind::Item(items.id_by_name("raw_iron").unwrap());
        let iron_ingot = ItemKind::Item(items.id_by_name("iron_ingot").unwrap());
        let iron_recipe = table.recipe(raw_iron).expect("raw_iron smelting recipe");
        assert_eq!(iron_recipe.output.kind, iron_ingot);
        assert_eq!(iron_recipe.output.count, 1);
        assert_eq!(iron_recipe.cook_ticks, 200);
        assert_eq!(iron_recipe.xp, 1);

        let cobble_recipe = table
            .recipe(ItemKind::Block(BLOCK_COBBLESTONE))
            .expect("cobblestone smelting recipe");
        assert_eq!(cobble_recipe.output.kind, ItemKind::Block(BLOCK_STONE));
        assert_eq!(cobble_recipe.xp, 1);

        let charcoal = ItemKind::Item(items.id_by_name("charcoal").unwrap());
        let log_recipe = table
            .recipe(ItemKind::Block(BLOCK_OAK_LOG))
            .expect("oak_log smelting recipe");
        assert_eq!(log_recipe.output.kind, charcoal);

        let clay_ball = ItemKind::Item(items.id_by_name("clay_ball").unwrap());
        let brick = ItemKind::Item(items.id_by_name("brick").unwrap());
        assert_eq!(table.recipe(clay_ball).unwrap().output.kind, brick);

        let potato = ItemKind::Item(items.id_by_name("potato").unwrap());
        let baked_potato = ItemKind::Item(items.id_by_name("baked_potato").unwrap());
        assert_eq!(table.recipe(potato).unwrap().output.kind, baked_potato);

        assert_eq!(
            table.lapis_lazuli(),
            items.id_by_name("lapis_lazuli").map(ItemKind::Item)
        );
        assert_eq!(
            table.blaze_powder(),
            items.id_by_name("blaze_powder").map(ItemKind::Item)
        );

        let empty = SmeltingTable::empty();
        assert_eq!(empty.recipe(raw_iron), None);
        assert_eq!(empty.lapis_lazuli(), None);
        assert_eq!(empty.blaze_powder(), None);
    }
}
