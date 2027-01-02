//! Compile-time `.rodata` smelting recipes (with `#logs`, `#iron_gear`, `#golden_gear`,
//! and `#copper_gear` expanded), fuel burn times, and fuel remainders translated from
//! `assets/smelting.json`.

use crate::{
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
    BLOCK_STRIPPED_SPRUCE_LOG, BLOCK_WOOD, FURNACE_SMELT_TICKS, ItemKind,
};

/// Static smelting recipe record stored directly in `.rodata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstSmeltRecipe {
    pub input: ItemKind,
    pub output: ItemKind,
    pub count: u8,
    pub cook_ticks: u16,
    pub xp: u16,
}

/// Static furnace fuel burn-time entry stored directly in `.rodata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstFuelDef {
    pub item: ItemKind,
    pub burn_ticks: u16,
    pub remainder: Option<ItemKind>,
}

const fn smelt(input: ItemKind, output: ItemKind, xp: u16) -> ConstSmeltRecipe {
    ConstSmeltRecipe {
        input,
        output,
        count: 1,
        cook_ticks: FURNACE_SMELT_TICKS,
        xp,
    }
}

const fn fuel(item: ItemKind, burn_ticks: u16, remainder: Option<ItemKind>) -> ConstFuelDef {
    ConstFuelDef {
        item,
        burn_ticks,
        remainder,
    }
}

pub const SMELTING_RECIPES: &[ConstSmeltRecipe] = &[
    // Iron
    smelt(ItemKind::Item(0x8001), ItemKind::Item(0x8008), 1), // raw_iron -> iron_ingot
    smelt(ItemKind::Block(BLOCK_IRON_ORE), ItemKind::Item(0x8008), 1),
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_IRON_ORE), ItemKind::Item(0x8008), 1),
    // Gold
    smelt(ItemKind::Item(0x8002), ItemKind::Item(0x800A), 1), // raw_gold -> gold_ingot
    smelt(ItemKind::Block(BLOCK_GOLD_ORE), ItemKind::Item(0x800A), 1),
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_GOLD_ORE), ItemKind::Item(0x800A), 1),
    // Copper
    smelt(ItemKind::Item(0x8003), ItemKind::Item(0x800C), 1), // raw_copper -> copper_ingot
    smelt(ItemKind::Block(BLOCK_COPPER_ORE), ItemKind::Item(0x800C), 1),
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_COPPER_ORE), ItemKind::Item(0x800C), 1),
    // Gems & minerals
    smelt(ItemKind::Block(BLOCK_COAL_ORE), ItemKind::Item(0x8000), 1), // coal
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_COAL_ORE), ItemKind::Item(0x8000), 1),
    smelt(ItemKind::Block(BLOCK_DIAMOND_ORE), ItemKind::Item(0x8004), 1), // diamond
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_DIAMOND_ORE), ItemKind::Item(0x8004), 1),
    smelt(ItemKind::Block(BLOCK_EMERALD_ORE), ItemKind::Item(0x8007), 1), // emerald
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_EMERALD_ORE), ItemKind::Item(0x8007), 1),
    smelt(ItemKind::Block(BLOCK_LAPIS_ORE), ItemKind::Item(0x8006), 1), // lapis_lazuli
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_LAPIS_ORE), ItemKind::Item(0x8006), 1),
    smelt(ItemKind::Block(BLOCK_REDSTONE_ORE), ItemKind::Item(0x8005), 1), // redstone
    smelt(ItemKind::Block(BLOCK_DEEPSLATE_REDSTONE_ORE), ItemKind::Item(0x8005), 1),
    // Stone, glass, brick
    smelt(ItemKind::Block(BLOCK_COBBLESTONE), ItemKind::Block(BLOCK_STONE), 1),
    smelt(ItemKind::Block(BLOCK_STONE), ItemKind::Block(BLOCK_SMOOTH_STONE), 1),
    smelt(ItemKind::Block(BLOCK_SAND), ItemKind::Block(BLOCK_GLASS), 1),
    smelt(ItemKind::Item(0x8011), ItemKind::Item(0x8012), 1), // clay_ball -> brick
    // Expanded #logs -> charcoal
    smelt(ItemKind::Block(BLOCK_OAK_LOG), ItemKind::Item(0x800E), 1),
    smelt(ItemKind::Block(BLOCK_BIRCH_LOG), ItemKind::Item(0x800E), 1),
    smelt(ItemKind::Block(BLOCK_SPRUCE_LOG), ItemKind::Item(0x800E), 1),
    smelt(ItemKind::Block(BLOCK_STRIPPED_OAK_LOG), ItemKind::Item(0x800E), 1),
    smelt(ItemKind::Block(BLOCK_STRIPPED_BIRCH_LOG), ItemKind::Item(0x800E), 1),
    smelt(ItemKind::Block(BLOCK_STRIPPED_SPRUCE_LOG), ItemKind::Item(0x800E), 1),
    // Food
    smelt(ItemKind::Item(0x8022), ItemKind::Item(0x8023), 1), // potato -> baked_potato
    // Expanded #iron_gear -> iron_nugget
    smelt(ItemKind::Item(0x8035), ItemKind::Item(0x8009), 1), // iron_sword
    smelt(ItemKind::Item(0x8036), ItemKind::Item(0x8009), 1), // iron_pickaxe
    smelt(ItemKind::Item(0x8037), ItemKind::Item(0x8009), 1), // iron_axe
    smelt(ItemKind::Item(0x8038), ItemKind::Item(0x8009), 1), // iron_shovel
    smelt(ItemKind::Item(0x8039), ItemKind::Item(0x8009), 1), // iron_hoe
    smelt(ItemKind::Item(0x804C), ItemKind::Item(0x8009), 1), // iron_helmet
    smelt(ItemKind::Item(0x804D), ItemKind::Item(0x8009), 1), // iron_chestplate
    smelt(ItemKind::Item(0x804E), ItemKind::Item(0x8009), 1), // iron_leggings
    smelt(ItemKind::Item(0x804F), ItemKind::Item(0x8009), 1), // iron_boots
    // Expanded #golden_gear -> gold_nugget
    smelt(ItemKind::Item(0x803A), ItemKind::Item(0x800B), 1), // golden_sword
    smelt(ItemKind::Item(0x803B), ItemKind::Item(0x800B), 1), // golden_pickaxe
    smelt(ItemKind::Item(0x803C), ItemKind::Item(0x800B), 1), // golden_axe
    smelt(ItemKind::Item(0x803D), ItemKind::Item(0x800B), 1), // golden_shovel
    smelt(ItemKind::Item(0x803E), ItemKind::Item(0x800B), 1), // golden_hoe
    smelt(ItemKind::Item(0x8050), ItemKind::Item(0x800B), 1), // golden_helmet
    smelt(ItemKind::Item(0x8051), ItemKind::Item(0x800B), 1), // golden_chestplate
    smelt(ItemKind::Item(0x8052), ItemKind::Item(0x800B), 1), // golden_leggings
    smelt(ItemKind::Item(0x8053), ItemKind::Item(0x800B), 1), // golden_boots
    // Expanded #copper_gear -> copper_nugget
    smelt(ItemKind::Item(0x8030), ItemKind::Item(0x800D), 1), // copper_sword
    smelt(ItemKind::Item(0x8031), ItemKind::Item(0x800D), 1), // copper_pickaxe
    smelt(ItemKind::Item(0x8032), ItemKind::Item(0x800D), 1), // copper_axe
    smelt(ItemKind::Item(0x8033), ItemKind::Item(0x800D), 1), // copper_shovel
    smelt(ItemKind::Item(0x8034), ItemKind::Item(0x800D), 1), // copper_hoe
    smelt(ItemKind::Item(0x8048), ItemKind::Item(0x800D), 1), // copper_helmet
    smelt(ItemKind::Item(0x8049), ItemKind::Item(0x800D), 1), // copper_chestplate
    smelt(ItemKind::Item(0x804A), ItemKind::Item(0x800D), 1), // copper_leggings
    smelt(ItemKind::Item(0x804B), ItemKind::Item(0x800D), 1), // copper_boots
];

pub const SMELTING_FUELS: &[ConstFuelDef] = &[
    fuel(ItemKind::Item(0x805C), 20_000, Some(ItemKind::Item(0x805A))), // lava_bucket -> bucket
    fuel(ItemKind::Block(BLOCK_COAL_BLOCK), 16_000, None),
    fuel(ItemKind::Item(0x8013), 2_400, None), // blaze_rod
    fuel(ItemKind::Item(0x8000), 1_600, None), // coal
    fuel(ItemKind::Item(0x800E), 1_600, None), // charcoal
    // Expanded #logs (300 ticks)
    fuel(ItemKind::Block(BLOCK_OAK_LOG), 300, None),
    fuel(ItemKind::Block(BLOCK_BIRCH_LOG), 300, None),
    fuel(ItemKind::Block(BLOCK_SPRUCE_LOG), 300, None),
    fuel(ItemKind::Block(BLOCK_STRIPPED_OAK_LOG), 300, None),
    fuel(ItemKind::Block(BLOCK_STRIPPED_BIRCH_LOG), 300, None),
    fuel(ItemKind::Block(BLOCK_STRIPPED_SPRUCE_LOG), 300, None),
    // Expanded #planks (300 ticks)
    fuel(ItemKind::Block(BLOCK_OAK_PLANKS), 300, None),
    fuel(ItemKind::Block(BLOCK_BIRCH_PLANKS), 300, None),
    fuel(ItemKind::Block(BLOCK_SPRUCE_PLANKS), 300, None),
    fuel(ItemKind::Block(BLOCK_WOOD), 300, None),
    // Expanded #wooden_blocks (300 ticks)
    fuel(ItemKind::Block(BLOCK_CRAFTING_TABLE), 300, None),
    fuel(ItemKind::Block(BLOCK_CHEST), 300, None),
    fuel(ItemKind::Block(BLOCK_BARREL), 300, None),
    fuel(ItemKind::Block(BLOCK_BOOKSHELF), 300, None),
    fuel(ItemKind::Block(BLOCK_CARTOGRAPHY_TABLE), 300, None),
    fuel(ItemKind::Block(BLOCK_FLETCHING_TABLE), 300, None),
    fuel(ItemKind::Block(BLOCK_LECTERN), 300, None),
    fuel(ItemKind::Block(BLOCK_LOOM), 300, None),
    fuel(ItemKind::Block(BLOCK_SMITHING_TABLE), 300, None),
    fuel(ItemKind::Block(BLOCK_COMPOSTER), 300, None),
    // Expanded #wooden_tools (200 ticks)
    fuel(ItemKind::Item(0x8026), 200, None), // wooden_sword
    fuel(ItemKind::Item(0x8027), 200, None), // wooden_pickaxe
    fuel(ItemKind::Item(0x8028), 200, None), // wooden_axe
    fuel(ItemKind::Item(0x8029), 200, None), // wooden_shovel
    fuel(ItemKind::Item(0x802A), 200, None), // wooden_hoe
    // Stick & expanded #saplings (100 ticks)
    fuel(ItemKind::Item(0x800F), 100, None), // stick
    fuel(ItemKind::Block(BLOCK_OAK_SAPLING), 100, None),
    fuel(ItemKind::Block(BLOCK_BIRCH_SAPLING), 100, None),
    fuel(ItemKind::Block(BLOCK_SPRUCE_SAPLING), 100, None),
];
