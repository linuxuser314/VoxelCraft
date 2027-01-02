use assetgen::smelting::{SMELTING_FUELS, SMELTING_RECIPES};
use rustc_hash::FxHashMap;

use crate::{BLOCK_AIR, ITEM_ROM, ItemKind, RomId, SLUG_INDEX, SlotStack, lookup_slug};

// WHY: Maps `ItemKind` directly to canonical `RomId` (block indices for `ItemKind::Block`,
// bit-15 item IDs for `ItemKind::Item`) so ROM smelting lookups compare `u16` values directly.
#[inline]
fn item_kind_to_rom_id(kind: ItemKind) -> Option<RomId> {
    match kind {
        ItemKind::Block(id) => RomId::block(id as u16),
        ItemKind::Item(id) => {
            let rom = RomId(id);
            rom.is_item().then_some(rom)
        }
    }
}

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

/// Data-driven smelting & fuel lookup table backed by `.rodata`
/// (`assetgen::smelting::{SMELTING_RECIPES, SMELTING_FUELS}`) by default.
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
    /// (`assetgen::smelting::{SMELTING_RECIPES, SMELTING_FUELS}`).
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
            let target = item_kind_to_rom_id(input)?;
            return SMELTING_RECIPES.iter().find_map(|r| {
                if r.input != target {
                    return None;
                }
                let output_kind = rom_id_to_item_kind(r.output)?;
                Some(SmeltRecipe {
                    output: SlotStack {
                        kind: output_kind,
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
            let Some(target) = item_kind_to_rom_id(fuel) else {
                return 0;
            };
            return SMELTING_FUELS
                .iter()
                .find_map(|f| (f.item == target).then_some(f.burn_ticks))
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
            let target = item_kind_to_rom_id(fuel)?;
            return SMELTING_FUELS
                .iter()
                .find_map(|f| (f.item == target).then_some(f.remainder))
                .flatten()
                .and_then(rom_id_to_item_kind);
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

        let iron_pickaxe = ItemKind::Item(items.id_by_name("iron_pickaxe").unwrap());
        let iron_nugget = ItemKind::Item(items.id_by_name("iron_nugget").unwrap());
        assert_eq!(table.recipe(iron_pickaxe).unwrap().output.kind, iron_nugget);

        let coal = ItemKind::Item(items.id_by_name("coal").unwrap());
        let lava_bucket = ItemKind::Item(items.id_by_name("lava_bucket").unwrap());
        let bucket = ItemKind::Item(items.id_by_name("bucket").unwrap());
        assert_eq!(table.fuel_ticks(ItemKind::Block(BLOCK_OAK_LOG)), 300);
        assert_eq!(table.fuel_ticks(coal), 1_600);
        assert_eq!(table.fuel_ticks(lava_bucket), 20_000);
        assert_eq!(table.fuel_remainder(lava_bucket), Some(bucket));

        assert_eq!(table.recipe(ItemKind::Block(BLOCK_AIR)), None);
        assert_eq!(table.fuel_ticks(ItemKind::Block(BLOCK_AIR)), 0);
        assert_eq!(table.fuel_remainder(ItemKind::Block(BLOCK_AIR)), None);

        let empty = SmeltingTable::empty();
        assert_eq!(empty.recipe(raw_iron), None);
        assert_eq!(empty.lapis_lazuli(), None);
        assert_eq!(empty.blaze_powder(), None);
    }
}
