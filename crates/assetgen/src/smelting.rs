//! Compile-time `.rodata` smelting recipes (with `#logs`, `#iron_gear`, `#golden_gear`,
//! and `#copper_gear` expanded), fuel burn times, and fuel remainders owned by `assetgen`.
//!
// WHY: Replaces the retired 30-entry `SMELTING_ROM` tuple table (`f32` XP) with this single
// canonical 57-entry table (`xp: u16 = 1`). Blocks use direct `BLOCK_ROM` IDs and pure items
// use bit-15 `ITEM_ROM` IDs so `world` maps `ItemKind` bijectively.

use crate::block_ids::{
    BLOCK_BARREL, BLOCK_BIRCH_LOG, BLOCK_BIRCH_PLANKS, BLOCK_BIRCH_SAPLING, BLOCK_BOOKSHELF,
    BLOCK_CARTOGRAPHY_TABLE, BLOCK_CHEST, BLOCK_COAL_BLOCK, BLOCK_COAL_ORE, BLOCK_COBBLESTONE,
    BLOCK_COMPOSTER, BLOCK_COPPER_ORE, BLOCK_CRAFTING_TABLE, BLOCK_DEEPSLATE_COAL_ORE,
    BLOCK_DEEPSLATE_COPPER_ORE, BLOCK_DEEPSLATE_DIAMOND_ORE, BLOCK_DEEPSLATE_EMERALD_ORE,
    BLOCK_DEEPSLATE_GOLD_ORE, BLOCK_DEEPSLATE_IRON_ORE, BLOCK_DEEPSLATE_LAPIS_ORE,
    BLOCK_DEEPSLATE_REDSTONE_ORE, BLOCK_DIAMOND_ORE, BLOCK_EMERALD_ORE, BLOCK_FLETCHING_TABLE,
    BLOCK_GLASS, BLOCK_GOLD_ORE, BLOCK_IRON_ORE, BLOCK_LAPIS_ORE, BLOCK_LECTERN, BLOCK_LOOM,
    BLOCK_OAK_LOG, BLOCK_OAK_PLANKS, BLOCK_OAK_SAPLING, BLOCK_REDSTONE_ORE, BLOCK_SAND,
    BLOCK_SMITHING_TABLE, BLOCK_SMOOTH_STONE, BLOCK_SPRUCE_LOG, BLOCK_SPRUCE_PLANKS,
    BLOCK_SPRUCE_SAPLING, BLOCK_STONE, BLOCK_STRIPPED_BIRCH_LOG, BLOCK_STRIPPED_OAK_LOG,
    BLOCK_STRIPPED_SPRUCE_LOG, BLOCK_WOOD,
};
use crate::types::RomId;

/// Standard furnace cook time in 20 TPS server ticks (10.0 seconds per item).
pub const FURNACE_SMELT_TICKS: u16 = 200;

/// Static smelting recipe record stored directly in `.rodata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstSmeltRecipe {
    pub input: RomId,
    pub output: RomId,
    pub count: u8,
    pub cook_ticks: u16,
    pub xp: u16,
}

/// Static furnace fuel burn-time entry stored directly in `.rodata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstFuelDef {
    pub item: RomId,
    pub burn_ticks: u16,
    pub remainder: Option<RomId>,
}

const fn blk(id: u8) -> RomId {
    assert!(id != 0, "block RomId must not be AIR");
    RomId(id as u16)
}

const fn itm(id: u16) -> RomId {
    assert!((id & RomId::ITEM_BIT) != 0, "item RomId must set ITEM_BIT");
    RomId(id)
}

const fn smelt(input: RomId, output: RomId, xp: u16) -> ConstSmeltRecipe {
    ConstSmeltRecipe {
        input,
        output,
        count: 1,
        cook_ticks: FURNACE_SMELT_TICKS,
        xp,
    }
}

const fn fuel(item: RomId, burn_ticks: u16, remainder: Option<RomId>) -> ConstFuelDef {
    ConstFuelDef {
        item,
        burn_ticks,
        remainder,
    }
}

pub const SMELTING_RECIPES: &[ConstSmeltRecipe] = &[
    // Iron
    smelt(itm(0x8001), itm(0x8008), 1), // raw_iron -> iron_ingot
    smelt(blk(BLOCK_IRON_ORE), itm(0x8008), 1),
    smelt(blk(BLOCK_DEEPSLATE_IRON_ORE), itm(0x8008), 1),
    // Gold
    smelt(itm(0x8002), itm(0x800A), 1), // raw_gold -> gold_ingot
    smelt(blk(BLOCK_GOLD_ORE), itm(0x800A), 1),
    smelt(blk(BLOCK_DEEPSLATE_GOLD_ORE), itm(0x800A), 1),
    // Copper
    smelt(itm(0x8003), itm(0x800C), 1), // raw_copper -> copper_ingot
    smelt(blk(BLOCK_COPPER_ORE), itm(0x800C), 1),
    smelt(blk(BLOCK_DEEPSLATE_COPPER_ORE), itm(0x800C), 1),
    // Gems & minerals
    smelt(blk(BLOCK_COAL_ORE), itm(0x8000), 1), // coal
    smelt(blk(BLOCK_DEEPSLATE_COAL_ORE), itm(0x8000), 1),
    smelt(blk(BLOCK_DIAMOND_ORE), itm(0x8004), 1), // diamond
    smelt(blk(BLOCK_DEEPSLATE_DIAMOND_ORE), itm(0x8004), 1),
    smelt(blk(BLOCK_EMERALD_ORE), itm(0x8007), 1), // emerald
    smelt(blk(BLOCK_DEEPSLATE_EMERALD_ORE), itm(0x8007), 1),
    smelt(blk(BLOCK_LAPIS_ORE), itm(0x8006), 1), // lapis_lazuli
    smelt(blk(BLOCK_DEEPSLATE_LAPIS_ORE), itm(0x8006), 1),
    smelt(blk(BLOCK_REDSTONE_ORE), itm(0x8005), 1), // redstone
    smelt(blk(BLOCK_DEEPSLATE_REDSTONE_ORE), itm(0x8005), 1),
    // Stone, glass, brick
    smelt(blk(BLOCK_COBBLESTONE), blk(BLOCK_STONE), 1),
    smelt(blk(BLOCK_STONE), blk(BLOCK_SMOOTH_STONE), 1),
    smelt(blk(BLOCK_SAND), blk(BLOCK_GLASS), 1),
    smelt(itm(0x8011), itm(0x8012), 1), // clay_ball -> brick
    // Expanded #logs -> charcoal
    smelt(blk(BLOCK_OAK_LOG), itm(0x800E), 1),
    smelt(blk(BLOCK_BIRCH_LOG), itm(0x800E), 1),
    smelt(blk(BLOCK_SPRUCE_LOG), itm(0x800E), 1),
    smelt(blk(BLOCK_STRIPPED_OAK_LOG), itm(0x800E), 1),
    smelt(blk(BLOCK_STRIPPED_BIRCH_LOG), itm(0x800E), 1),
    smelt(blk(BLOCK_STRIPPED_SPRUCE_LOG), itm(0x800E), 1),
    // Food
    smelt(itm(0x8022), itm(0x8023), 1), // potato -> baked_potato
    // Expanded #iron_gear -> iron_nugget
    smelt(itm(0x8035), itm(0x8009), 1), // iron_sword
    smelt(itm(0x8036), itm(0x8009), 1), // iron_pickaxe
    smelt(itm(0x8037), itm(0x8009), 1), // iron_axe
    smelt(itm(0x8038), itm(0x8009), 1), // iron_shovel
    smelt(itm(0x8039), itm(0x8009), 1), // iron_hoe
    smelt(itm(0x804C), itm(0x8009), 1), // iron_helmet
    smelt(itm(0x804D), itm(0x8009), 1), // iron_chestplate
    smelt(itm(0x804E), itm(0x8009), 1), // iron_leggings
    smelt(itm(0x804F), itm(0x8009), 1), // iron_boots
    // Expanded #golden_gear -> gold_nugget
    smelt(itm(0x803A), itm(0x800B), 1), // golden_sword
    smelt(itm(0x803B), itm(0x800B), 1), // golden_pickaxe
    smelt(itm(0x803C), itm(0x800B), 1), // golden_axe
    smelt(itm(0x803D), itm(0x800B), 1), // golden_shovel
    smelt(itm(0x803E), itm(0x800B), 1), // golden_hoe
    smelt(itm(0x8050), itm(0x800B), 1), // golden_helmet
    smelt(itm(0x8051), itm(0x800B), 1), // golden_chestplate
    smelt(itm(0x8052), itm(0x800B), 1), // golden_leggings
    smelt(itm(0x8053), itm(0x800B), 1), // golden_boots
    // Expanded #copper_gear -> copper_nugget
    smelt(itm(0x8030), itm(0x800D), 1), // copper_sword
    smelt(itm(0x8031), itm(0x800D), 1), // copper_pickaxe
    smelt(itm(0x8032), itm(0x800D), 1), // copper_axe
    smelt(itm(0x8033), itm(0x800D), 1), // copper_shovel
    smelt(itm(0x8034), itm(0x800D), 1), // copper_hoe
    smelt(itm(0x8048), itm(0x800D), 1), // copper_helmet
    smelt(itm(0x8049), itm(0x800D), 1), // copper_chestplate
    smelt(itm(0x804A), itm(0x800D), 1), // copper_leggings
    smelt(itm(0x804B), itm(0x800D), 1), // copper_boots
];

pub const SMELTING_FUELS: &[ConstFuelDef] = &[
    fuel(itm(0x805C), 20_000, Some(itm(0x805A))), // lava_bucket -> bucket
    fuel(blk(BLOCK_COAL_BLOCK), 16_000, None),
    fuel(itm(0x8013), 2_400, None), // blaze_rod
    fuel(itm(0x8000), 1_600, None), // coal
    fuel(itm(0x800E), 1_600, None), // charcoal
    // Expanded #logs (300 ticks)
    fuel(blk(BLOCK_OAK_LOG), 300, None),
    fuel(blk(BLOCK_BIRCH_LOG), 300, None),
    fuel(blk(BLOCK_SPRUCE_LOG), 300, None),
    fuel(blk(BLOCK_STRIPPED_OAK_LOG), 300, None),
    fuel(blk(BLOCK_STRIPPED_BIRCH_LOG), 300, None),
    fuel(blk(BLOCK_STRIPPED_SPRUCE_LOG), 300, None),
    // Expanded #planks (300 ticks)
    fuel(blk(BLOCK_OAK_PLANKS), 300, None),
    fuel(blk(BLOCK_BIRCH_PLANKS), 300, None),
    fuel(blk(BLOCK_SPRUCE_PLANKS), 300, None),
    fuel(blk(BLOCK_WOOD), 300, None),
    // Expanded #wooden_blocks (300 ticks)
    fuel(blk(BLOCK_CRAFTING_TABLE), 300, None),
    fuel(blk(BLOCK_CHEST), 300, None),
    fuel(blk(BLOCK_BARREL), 300, None),
    fuel(blk(BLOCK_BOOKSHELF), 300, None),
    fuel(blk(BLOCK_CARTOGRAPHY_TABLE), 300, None),
    fuel(blk(BLOCK_FLETCHING_TABLE), 300, None),
    fuel(blk(BLOCK_LECTERN), 300, None),
    fuel(blk(BLOCK_LOOM), 300, None),
    fuel(blk(BLOCK_SMITHING_TABLE), 300, None),
    fuel(blk(BLOCK_COMPOSTER), 300, None),
    // Expanded #wooden_tools (200 ticks)
    fuel(itm(0x8026), 200, None), // wooden_sword
    fuel(itm(0x8027), 200, None), // wooden_pickaxe
    fuel(itm(0x8028), 200, None), // wooden_axe
    fuel(itm(0x8029), 200, None), // wooden_shovel
    fuel(itm(0x802A), 200, None), // wooden_hoe
    // Stick & expanded #saplings (100 ticks)
    fuel(itm(0x800F), 100, None), // stick
    fuel(blk(BLOCK_OAK_SAPLING), 100, None),
    fuel(blk(BLOCK_BIRCH_SAPLING), 100, None),
    fuel(blk(BLOCK_SPRUCE_SAPLING), 100, None),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::*;
    use crate::{BLOCK_ROM, ITEM_ROM};

    fn assert_canonical_rom_id(id: RomId, ctx: &str) {
        if let Some(block_idx) = id.block_index() {
            assert!(
                block_idx < BLOCK_ROM.len(),
                "{ctx}: block RomId {id:?} out of bounds"
            );
        } else if let Some(item_idx) = id.item_index() {
            let entry = ITEM_ROM
                .get(item_idx)
                .unwrap_or_else(|| panic!("{ctx}: item RomId {id:?} out of bounds"));
            assert_eq!(
                entry.places_block, None,
                "{ctx}: placeable block-item '{id:?}' ('{}') must use block RomId",
                entry.slug
            );
        } else {
            panic!("{ctx}: unexpected AIR RomId");
        }
    }

    #[test]
    fn smelting_recipes_and_fuels_valid_unique_and_cover_tags() {
        assert_eq!(SMELTING_RECIPES.len(), 57);
        assert_eq!(SMELTING_FUELS.len(), 34);

        for (i, r) in SMELTING_RECIPES.iter().enumerate() {
            assert_canonical_rom_id(r.input, "SMELTING_RECIPES.input");
            assert_canonical_rom_id(r.output, "SMELTING_RECIPES.output");
            assert!(r.count > 0);
            assert!(r.cook_ticks > 0);
            for other in &SMELTING_RECIPES[i + 1..] {
                assert_ne!(
                    r.input, other.input,
                    "duplicate SMELTING_RECIPES input {:?}",
                    r.input
                );
            }
        }

        for (i, f) in SMELTING_FUELS.iter().enumerate() {
            assert_canonical_rom_id(f.item, "SMELTING_FUELS.item");
            assert!(f.burn_ticks > 0);
            if let Some(rem) = f.remainder {
                assert_canonical_rom_id(rem, "SMELTING_FUELS.remainder");
            }
            for other in &SMELTING_FUELS[i + 1..] {
                assert_ne!(
                    f.item, other.item,
                    "duplicate SMELTING_FUELS item {:?}",
                    f.item
                );
            }
        }

        for &id in TAG_LOGS
            .iter()
            .chain(TAG_IRON_GEAR)
            .chain(TAG_GOLDEN_GEAR)
            .chain(TAG_COPPER_GEAR)
        {
            assert!(
                SMELTING_RECIPES.iter().any(|r| r.input == id),
                "SMELTING_RECIPES missing tag member {id:?}"
            );
        }

        for &id in TAG_LOGS
            .iter()
            .chain(TAG_PLANKS)
            .chain(TAG_WOODEN_BLOCKS)
            .chain(TAG_WOODEN_TOOLS)
            .chain(TAG_SAPLINGS)
        {
            assert!(
                SMELTING_FUELS.iter().any(|f| f.item == id),
                "SMELTING_FUELS missing tag member {id:?}"
            );
        }
    }
}

