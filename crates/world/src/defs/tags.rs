//! Compile-time `.rodata` item/block tag slices translated from
//! `assets/recipes/tags.json` and `assets/smelting.json`.

use crate::{
    BLOCK_BARREL, BLOCK_BIRCH_LOG, BLOCK_BIRCH_PLANKS, BLOCK_BIRCH_SAPLING, BLOCK_BOOKSHELF,
    BLOCK_CARTOGRAPHY_TABLE, BLOCK_CHEST, BLOCK_COBBLESTONE, BLOCK_COMPOSTER,
    BLOCK_CRAFTING_TABLE, BLOCK_DEEPSLATE, BLOCK_FLETCHING_TABLE, BLOCK_LECTERN, BLOCK_LOOM,
    BLOCK_OAK_LOG, BLOCK_OAK_PLANKS, BLOCK_OAK_SAPLING, BLOCK_SMITHING_TABLE, BLOCK_SPRUCE_LOG,
    BLOCK_SPRUCE_PLANKS, BLOCK_SPRUCE_SAPLING, BLOCK_STRIPPED_BIRCH_LOG, BLOCK_STRIPPED_OAK_LOG,
    BLOCK_STRIPPED_SPRUCE_LOG, BLOCK_WOOD, ItemKind,
};

pub const TAG_LOGS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_OAK_LOG),
    ItemKind::Block(BLOCK_BIRCH_LOG),
    ItemKind::Block(BLOCK_SPRUCE_LOG),
    ItemKind::Block(BLOCK_STRIPPED_OAK_LOG),
    ItemKind::Block(BLOCK_STRIPPED_BIRCH_LOG),
    ItemKind::Block(BLOCK_STRIPPED_SPRUCE_LOG),
];

pub const TAG_PLANKS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_OAK_PLANKS),
    ItemKind::Block(BLOCK_BIRCH_PLANKS),
    ItemKind::Block(BLOCK_SPRUCE_PLANKS),
    ItemKind::Block(BLOCK_WOOD),
];

pub const TAG_STONE_TOOL_MATERIALS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_COBBLESTONE),
    ItemKind::Block(BLOCK_DEEPSLATE),
];

pub const TAG_WOODEN_BLOCKS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_CRAFTING_TABLE),
    ItemKind::Block(BLOCK_CHEST),
    ItemKind::Block(BLOCK_BARREL),
    ItemKind::Block(BLOCK_BOOKSHELF),
    ItemKind::Block(BLOCK_CARTOGRAPHY_TABLE),
    ItemKind::Block(BLOCK_FLETCHING_TABLE),
    ItemKind::Block(BLOCK_LECTERN),
    ItemKind::Block(BLOCK_LOOM),
    ItemKind::Block(BLOCK_SMITHING_TABLE),
    ItemKind::Block(BLOCK_COMPOSTER),
];

pub const TAG_WOODEN_TOOLS: &[ItemKind] = &[
    ItemKind::Item(0x8026), // wooden_sword
    ItemKind::Item(0x8027), // wooden_pickaxe
    ItemKind::Item(0x8028), // wooden_axe
    ItemKind::Item(0x8029), // wooden_shovel
    ItemKind::Item(0x802A), // wooden_hoe
];

pub const TAG_SAPLINGS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_OAK_SAPLING),
    ItemKind::Block(BLOCK_BIRCH_SAPLING),
    ItemKind::Block(BLOCK_SPRUCE_SAPLING),
];

pub const TAG_IRON_GEAR: &[ItemKind] = &[
    ItemKind::Item(0x8035), // iron_sword
    ItemKind::Item(0x8036), // iron_pickaxe
    ItemKind::Item(0x8037), // iron_axe
    ItemKind::Item(0x8038), // iron_shovel
    ItemKind::Item(0x8039), // iron_hoe
    ItemKind::Item(0x804C), // iron_helmet
    ItemKind::Item(0x804D), // iron_chestplate
    ItemKind::Item(0x804E), // iron_leggings
    ItemKind::Item(0x804F), // iron_boots
];

pub const TAG_GOLDEN_GEAR: &[ItemKind] = &[
    ItemKind::Item(0x803A), // golden_sword
    ItemKind::Item(0x803B), // golden_pickaxe
    ItemKind::Item(0x803C), // golden_axe
    ItemKind::Item(0x803D), // golden_shovel
    ItemKind::Item(0x803E), // golden_hoe
    ItemKind::Item(0x8050), // golden_helmet
    ItemKind::Item(0x8051), // golden_chestplate
    ItemKind::Item(0x8052), // golden_leggings
    ItemKind::Item(0x8053), // golden_boots
];

pub const TAG_COPPER_GEAR: &[ItemKind] = &[
    ItemKind::Item(0x8030), // copper_sword
    ItemKind::Item(0x8031), // copper_pickaxe
    ItemKind::Item(0x8032), // copper_axe
    ItemKind::Item(0x8033), // copper_shovel
    ItemKind::Item(0x8034), // copper_hoe
    ItemKind::Item(0x8048), // copper_helmet
    ItemKind::Item(0x8049), // copper_chestplate
    ItemKind::Item(0x804A), // copper_leggings
    ItemKind::Item(0x804B), // copper_boots
];
