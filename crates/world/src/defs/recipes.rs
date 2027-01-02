//! Compile-time `.rodata` crafting recipe table schema and entries.
//!
//! Ported verbatim from `assets/recipes/{tags,armor,building,combat,food,storage_blocks,tools_and_utilities,workstations}.json`.

use crate::{
    BLOCK_ANVIL, BLOCK_BARREL, BLOCK_BIRCH_LOG, BLOCK_BIRCH_PLANKS, BLOCK_BLAST_FURNACE,
    BLOCK_BOOKSHELF, BLOCK_BREWING_STAND, BLOCK_BRICK, BLOCK_CARTOGRAPHY_TABLE, BLOCK_CAULDRON,
    BLOCK_CHEST, BLOCK_COAL_BLOCK, BLOCK_COBBLESTONE, BLOCK_COMPOSTER, BLOCK_COPPER_BLOCK,
    BLOCK_CRAFTING_TABLE, BLOCK_DEEPSLATE, BLOCK_DIAMOND_BLOCK, BLOCK_DIRT, BLOCK_EMERALD_BLOCK,
    BLOCK_ENCHANTING_TABLE, BLOCK_FARMLAND_DRY, BLOCK_FLETCHING_TABLE, BLOCK_FURNACE, BLOCK_GLASS,
    BLOCK_GOLD_BLOCK, BLOCK_GRASS, BLOCK_GRINDSTONE, BLOCK_HAY_BLOCK, BLOCK_IRON_BLOCK,
    BLOCK_LAPIS_BLOCK, BLOCK_LECTERN, BLOCK_LOOM, BLOCK_OAK_LEAVES, BLOCK_OAK_LOG,
    BLOCK_OAK_PLANKS, BLOCK_OBSIDIAN, BLOCK_RAW_COPPER_BLOCK, BLOCK_RAW_GOLD_BLOCK,
    BLOCK_RAW_IRON_BLOCK, BLOCK_REDSTONE_BLOCK, BLOCK_SAND, BLOCK_SMITHING_TABLE, BLOCK_SMOKER,
    BLOCK_SMOOTH_STONE, BLOCK_SPRUCE_LOG, BLOCK_SPRUCE_PLANKS, BLOCK_STONE, BLOCK_STONECUTTER,
    BLOCK_STRIPPED_BIRCH_LOG, BLOCK_STRIPPED_OAK_LOG, BLOCK_STRIPPED_SPRUCE_LOG, BLOCK_SUGARCANE,
    BLOCK_WOOD, ItemKind,
};

/// Static block or item reference resolved once into `ItemKind` when materializing `RecipeRegistry`.
// WHY: Item IDs live in generated `SLUG_INDEX`/`ITEM_ROM`; storing slugs avoids brittle hardcoded hex IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstItemRef {
    Block(u8),
    ItemSlug(&'static str),
}

/// Static ingredient matcher referencing either a single item/block or a tag slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstIngredient {
    Exact(ConstItemRef),
    AnyOf(&'static [ItemKind]),
}

/// Static shaped crafting pattern (trimmed bounding box, row-major).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstShapedPattern {
    pub width: usize,
    pub height: usize,
    pub cells: &'static [Option<ConstIngredient>],
    pub mirror: bool,
}

/// Static crafting recipe pattern stored in `.rodata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstRecipePattern {
    Shaped(ConstShapedPattern),
    Shapeless(&'static [ConstIngredient]),
}

/// Static crafting recipe definition stored in `.rodata`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstRecipe {
    pub id: &'static str,
    pub pattern: ConstRecipePattern,
    pub output: ConstItemRef,
    pub count: u8,
}

// WHY: Kept module-private so `defs::mod` glob re-exports resolve `TAG_*` uniquely from `defs::tags`.
const TAG_PLANKS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_OAK_PLANKS),
    ItemKind::Block(BLOCK_BIRCH_PLANKS),
    ItemKind::Block(BLOCK_SPRUCE_PLANKS),
    ItemKind::Block(BLOCK_WOOD),
];

const TAG_LOGS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_OAK_LOG),
    ItemKind::Block(BLOCK_BIRCH_LOG),
    ItemKind::Block(BLOCK_SPRUCE_LOG),
    ItemKind::Block(BLOCK_STRIPPED_OAK_LOG),
    ItemKind::Block(BLOCK_STRIPPED_BIRCH_LOG),
    ItemKind::Block(BLOCK_STRIPPED_SPRUCE_LOG),
];

const TAG_STONE_TOOL_MATERIALS: &[ItemKind] = &[
    ItemKind::Block(BLOCK_COBBLESTONE),
    ItemKind::Block(BLOCK_DEEPSLATE),
];

const fn blk(id: u8) -> ConstIngredient {
    ConstIngredient::Exact(ConstItemRef::Block(id))
}

const fn item(slug: &'static str) -> ConstIngredient {
    ConstIngredient::Exact(ConstItemRef::ItemSlug(slug))
}

const fn tag(entries: &'static [ItemKind]) -> ConstIngredient {
    ConstIngredient::AnyOf(entries)
}

// WHY: Macros expand slice literals directly inside `const RECIPES` so Rust promotes them to `'static`.
macro_rules! shaped_helmet {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[Some($mat), Some($mat), Some($mat), Some($mat), None, Some($mat)],
            mirror: true,
        }
    };
}

macro_rules! shaped_chestplate {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some($mat), None, Some($mat),
                Some($mat), Some($mat), Some($mat),
                Some($mat), Some($mat), Some($mat),
            ],
            mirror: true,
        }
    };
}

macro_rules! shaped_leggings {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some($mat), Some($mat), Some($mat),
                Some($mat), None, Some($mat),
                Some($mat), None, Some($mat),
            ],
            mirror: true,
        }
    };
}

macro_rules! shaped_boots {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[Some($mat), None, Some($mat), Some($mat), None, Some($mat)],
            mirror: true,
        }
    };
}

macro_rules! shaped_sword {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 1,
            height: 3,
            cells: &[Some($mat), Some($mat), Some(item("stick"))],
            mirror: true,
        }
    };
}

macro_rules! shaped_pickaxe {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some($mat), Some($mat), Some($mat),
                None, Some(item("stick")), None,
                None, Some(item("stick")), None,
            ],
            mirror: true,
        }
    };
}

macro_rules! shaped_axe {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 2,
            height: 3,
            cells: &[
                Some($mat), Some($mat),
                Some($mat), Some(item("stick")),
                None, Some(item("stick")),
            ],
            mirror: true,
        }
    };
}

macro_rules! shaped_shovel {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 1,
            height: 3,
            cells: &[Some($mat), Some(item("stick")), Some(item("stick"))],
            mirror: true,
        }
    };
}

macro_rules! shaped_hoe {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 2,
            height: 3,
            cells: &[
                Some($mat), Some($mat),
                None, Some(item("stick")),
                None, Some(item("stick")),
            ],
            mirror: true,
        }
    };
}

macro_rules! shaped_3x3_solid {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some($mat), Some($mat), Some($mat),
                Some($mat), Some($mat), Some($mat),
                Some($mat), Some($mat), Some($mat),
            ],
            mirror: true,
        }
    };
}

macro_rules! shaped_3x3_ring {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some($mat), Some($mat), Some($mat),
                Some($mat), None, Some($mat),
                Some($mat), Some($mat), Some($mat),
            ],
            mirror: true,
        }
    };
}

macro_rules! shaped_2x2_solid {
    ($mat:expr) => {
        ConstShapedPattern {
            width: 2,
            height: 2,
            cells: &[Some($mat), Some($mat), Some($mat), Some($mat)],
            mirror: true,
        }
    };
}

/// Complete `.rodata` crafting recipe table (126 recipes across all 7 categories).
pub const RECIPES: &[ConstRecipe] = &[
    // --- armor ---
    ConstRecipe { id: "leather_helmet", pattern: ConstRecipePattern::Shaped(shaped_helmet!(item("leather"))), output: ConstItemRef::ItemSlug("leather_helmet"), count: 1 },
    ConstRecipe { id: "leather_chestplate", pattern: ConstRecipePattern::Shaped(shaped_chestplate!(item("leather"))), output: ConstItemRef::ItemSlug("leather_chestplate"), count: 1 },
    ConstRecipe { id: "leather_leggings", pattern: ConstRecipePattern::Shaped(shaped_leggings!(item("leather"))), output: ConstItemRef::ItemSlug("leather_leggings"), count: 1 },
    ConstRecipe { id: "leather_boots", pattern: ConstRecipePattern::Shaped(shaped_boots!(item("leather"))), output: ConstItemRef::ItemSlug("leather_boots"), count: 1 },
    ConstRecipe { id: "copper_helmet", pattern: ConstRecipePattern::Shaped(shaped_helmet!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_helmet"), count: 1 },
    ConstRecipe { id: "copper_chestplate", pattern: ConstRecipePattern::Shaped(shaped_chestplate!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_chestplate"), count: 1 },
    ConstRecipe { id: "copper_leggings", pattern: ConstRecipePattern::Shaped(shaped_leggings!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_leggings"), count: 1 },
    ConstRecipe { id: "copper_boots", pattern: ConstRecipePattern::Shaped(shaped_boots!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_boots"), count: 1 },
    ConstRecipe { id: "iron_helmet", pattern: ConstRecipePattern::Shaped(shaped_helmet!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_helmet"), count: 1 },
    ConstRecipe { id: "iron_chestplate", pattern: ConstRecipePattern::Shaped(shaped_chestplate!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_chestplate"), count: 1 },
    ConstRecipe { id: "iron_leggings", pattern: ConstRecipePattern::Shaped(shaped_leggings!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_leggings"), count: 1 },
    ConstRecipe { id: "iron_boots", pattern: ConstRecipePattern::Shaped(shaped_boots!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_boots"), count: 1 },
    ConstRecipe { id: "golden_helmet", pattern: ConstRecipePattern::Shaped(shaped_helmet!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_helmet"), count: 1 },
    ConstRecipe { id: "golden_chestplate", pattern: ConstRecipePattern::Shaped(shaped_chestplate!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_chestplate"), count: 1 },
    ConstRecipe { id: "golden_leggings", pattern: ConstRecipePattern::Shaped(shaped_leggings!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_leggings"), count: 1 },
    ConstRecipe { id: "golden_boots", pattern: ConstRecipePattern::Shaped(shaped_boots!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_boots"), count: 1 },
    ConstRecipe { id: "diamond_helmet", pattern: ConstRecipePattern::Shaped(shaped_helmet!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_helmet"), count: 1 },
    ConstRecipe { id: "diamond_chestplate", pattern: ConstRecipePattern::Shaped(shaped_chestplate!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_chestplate"), count: 1 },
    ConstRecipe { id: "diamond_leggings", pattern: ConstRecipePattern::Shaped(shaped_leggings!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_leggings"), count: 1 },
    ConstRecipe { id: "diamond_boots", pattern: ConstRecipePattern::Shaped(shaped_boots!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_boots"), count: 1 },
    // --- building ---
    ConstRecipe { id: "oak_planks", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_OAK_LOG)]), output: ConstItemRef::Block(BLOCK_OAK_PLANKS), count: 4 },
    ConstRecipe { id: "birch_planks", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_BIRCH_LOG)]), output: ConstItemRef::Block(BLOCK_BIRCH_PLANKS), count: 4 },
    ConstRecipe { id: "spruce_planks", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_SPRUCE_LOG)]), output: ConstItemRef::Block(BLOCK_SPRUCE_PLANKS), count: 4 },
    ConstRecipe { id: "crafting_table", pattern: ConstRecipePattern::Shaped(shaped_2x2_solid!(tag(TAG_PLANKS))), output: ConstItemRef::Block(BLOCK_CRAFTING_TABLE), count: 1 },
    ConstRecipe { id: "deepslate_from_stone", pattern: ConstRecipePattern::Shaped(shaped_2x2_solid!(blk(BLOCK_STONE))), output: ConstItemRef::Block(BLOCK_DEEPSLATE), count: 4 },
    ConstRecipe {
        id: "brick_from_stone_and_dirt",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 2,
            height: 2,
            cells: &[Some(blk(BLOCK_STONE)), Some(blk(BLOCK_DIRT)), Some(blk(BLOCK_DIRT)), Some(blk(BLOCK_STONE))],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_BRICK),
        count: 4,
    },
    ConstRecipe { id: "glass_from_sand_and_coal", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_SAND), item("coal")]), output: ConstItemRef::Block(BLOCK_GLASS), count: 2 },
    ConstRecipe { id: "grass_from_dirt_and_leaves", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_DIRT), blk(BLOCK_OAK_LEAVES)]), output: ConstItemRef::Block(BLOCK_GRASS), count: 1 },
    ConstRecipe { id: "grass_from_dirt_and_sugarcane", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_DIRT), blk(BLOCK_SUGARCANE)]), output: ConstItemRef::Block(BLOCK_GRASS), count: 1 },
    ConstRecipe {
        id: "wood_planks_classic",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_WOOD),
        count: 6,
    },
    ConstRecipe {
        id: "farmland_dry_row",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 1,
            cells: &[Some(blk(BLOCK_DIRT)), Some(blk(BLOCK_DIRT)), Some(blk(BLOCK_DIRT))],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_FARMLAND_DRY),
        count: 3,
    },
    ConstRecipe {
        id: "glass_bulk",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(blk(BLOCK_SAND)), Some(blk(BLOCK_SAND)), Some(blk(BLOCK_SAND)),
                Some(blk(BLOCK_SAND)), Some(item("coal")), Some(blk(BLOCK_SAND)),
                Some(blk(BLOCK_SAND)), Some(blk(BLOCK_SAND)), Some(blk(BLOCK_SAND)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_GLASS),
        count: 8,
    },
    ConstRecipe {
        id: "obsidian_infusion",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(blk(BLOCK_DEEPSLATE)), Some(blk(BLOCK_DEEPSLATE)), Some(blk(BLOCK_DEEPSLATE)),
                Some(blk(BLOCK_DEEPSLATE)), Some(item("diamond")), Some(blk(BLOCK_DEEPSLATE)),
                Some(blk(BLOCK_DEEPSLATE)), Some(blk(BLOCK_DEEPSLATE)), Some(blk(BLOCK_DEEPSLATE)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_OBSIDIAN),
        count: 4,
    },
    ConstRecipe { id: "oak_planks_from_stripped", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_STRIPPED_OAK_LOG)]), output: ConstItemRef::Block(BLOCK_OAK_PLANKS), count: 4 },
    ConstRecipe { id: "birch_planks_from_stripped", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_STRIPPED_BIRCH_LOG)]), output: ConstItemRef::Block(BLOCK_BIRCH_PLANKS), count: 4 },
    ConstRecipe { id: "spruce_planks_from_stripped", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_STRIPPED_SPRUCE_LOG)]), output: ConstItemRef::Block(BLOCK_SPRUCE_PLANKS), count: 4 },
    ConstRecipe {
        id: "stick",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 1,
            height: 2,
            cells: &[Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS))],
            mirror: true,
        }),
        output: ConstItemRef::ItemSlug("stick"),
        count: 4,
    },
    // --- combat ---
    ConstRecipe { id: "wooden_sword", pattern: ConstRecipePattern::Shaped(shaped_sword!(tag(TAG_PLANKS))), output: ConstItemRef::ItemSlug("wooden_sword"), count: 1 },
    ConstRecipe { id: "stone_sword", pattern: ConstRecipePattern::Shaped(shaped_sword!(tag(TAG_STONE_TOOL_MATERIALS))), output: ConstItemRef::ItemSlug("stone_sword"), count: 1 },
    ConstRecipe { id: "copper_sword", pattern: ConstRecipePattern::Shaped(shaped_sword!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_sword"), count: 1 },
    ConstRecipe { id: "iron_sword", pattern: ConstRecipePattern::Shaped(shaped_sword!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_sword"), count: 1 },
    ConstRecipe { id: "golden_sword", pattern: ConstRecipePattern::Shaped(shaped_sword!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_sword"), count: 1 },
    ConstRecipe { id: "diamond_sword", pattern: ConstRecipePattern::Shaped(shaped_sword!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_sword"), count: 1 },
    // --- food ---
    ConstRecipe {
        id: "bread",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 1,
            cells: &[Some(item("wheat")), Some(item("wheat")), Some(item("wheat"))],
            mirror: true,
        }),
        output: ConstItemRef::ItemSlug("bread"),
        count: 1,
    },
    ConstRecipe {
        id: "golden_carrot",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(item("gold_nugget")), Some(item("gold_nugget")), Some(item("gold_nugget")),
                Some(item("gold_nugget")), Some(item("carrot")), Some(item("gold_nugget")),
                Some(item("gold_nugget")), Some(item("gold_nugget")), Some(item("gold_nugget")),
            ],
            mirror: true,
        }),
        output: ConstItemRef::ItemSlug("golden_carrot"),
        count: 1,
    },
    // --- storage_blocks ---
    ConstRecipe { id: "brick_block", pattern: ConstRecipePattern::Shaped(shaped_2x2_solid!(item("brick"))), output: ConstItemRef::Block(BLOCK_BRICK), count: 1 },
    ConstRecipe { id: "hay_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("wheat"))), output: ConstItemRef::Block(BLOCK_HAY_BLOCK), count: 1 },
    ConstRecipe { id: "wheat_from_hay_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_HAY_BLOCK)]), output: ConstItemRef::ItemSlug("wheat"), count: 9 },
    ConstRecipe { id: "coal_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("coal"))), output: ConstItemRef::Block(BLOCK_COAL_BLOCK), count: 1 },
    ConstRecipe { id: "coal_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_COAL_BLOCK)]), output: ConstItemRef::ItemSlug("coal"), count: 9 },
    ConstRecipe { id: "iron_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("iron_ingot"))), output: ConstItemRef::Block(BLOCK_IRON_BLOCK), count: 1 },
    ConstRecipe { id: "iron_ingot_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_IRON_BLOCK)]), output: ConstItemRef::ItemSlug("iron_ingot"), count: 9 },
    ConstRecipe { id: "raw_iron_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("raw_iron"))), output: ConstItemRef::Block(BLOCK_RAW_IRON_BLOCK), count: 1 },
    ConstRecipe { id: "raw_iron_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_RAW_IRON_BLOCK)]), output: ConstItemRef::ItemSlug("raw_iron"), count: 9 },
    ConstRecipe { id: "gold_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("gold_ingot"))), output: ConstItemRef::Block(BLOCK_GOLD_BLOCK), count: 1 },
    ConstRecipe { id: "gold_ingot_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_GOLD_BLOCK)]), output: ConstItemRef::ItemSlug("gold_ingot"), count: 9 },
    ConstRecipe { id: "raw_gold_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("raw_gold"))), output: ConstItemRef::Block(BLOCK_RAW_GOLD_BLOCK), count: 1 },
    ConstRecipe { id: "raw_gold_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_RAW_GOLD_BLOCK)]), output: ConstItemRef::ItemSlug("raw_gold"), count: 9 },
    ConstRecipe { id: "copper_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("copper_ingot"))), output: ConstItemRef::Block(BLOCK_COPPER_BLOCK), count: 1 },
    ConstRecipe { id: "copper_ingot_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_COPPER_BLOCK)]), output: ConstItemRef::ItemSlug("copper_ingot"), count: 9 },
    ConstRecipe { id: "raw_copper_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("raw_copper"))), output: ConstItemRef::Block(BLOCK_RAW_COPPER_BLOCK), count: 1 },
    ConstRecipe { id: "raw_copper_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_RAW_COPPER_BLOCK)]), output: ConstItemRef::ItemSlug("raw_copper"), count: 9 },
    ConstRecipe { id: "diamond_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("diamond"))), output: ConstItemRef::Block(BLOCK_DIAMOND_BLOCK), count: 1 },
    ConstRecipe { id: "diamond_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_DIAMOND_BLOCK)]), output: ConstItemRef::ItemSlug("diamond"), count: 9 },
    ConstRecipe { id: "emerald_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("emerald"))), output: ConstItemRef::Block(BLOCK_EMERALD_BLOCK), count: 1 },
    ConstRecipe { id: "emerald_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_EMERALD_BLOCK)]), output: ConstItemRef::ItemSlug("emerald"), count: 9 },
    ConstRecipe { id: "lapis_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("lapis_lazuli"))), output: ConstItemRef::Block(BLOCK_LAPIS_BLOCK), count: 1 },
    ConstRecipe { id: "lapis_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_LAPIS_BLOCK)]), output: ConstItemRef::ItemSlug("lapis_lazuli"), count: 9 },
    ConstRecipe { id: "redstone_block", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("redstone"))), output: ConstItemRef::Block(BLOCK_REDSTONE_BLOCK), count: 1 },
    ConstRecipe { id: "redstone_from_block", pattern: ConstRecipePattern::Shapeless(&[blk(BLOCK_REDSTONE_BLOCK)]), output: ConstItemRef::ItemSlug("redstone"), count: 9 },
    ConstRecipe { id: "iron_ingot_from_nuggets", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("iron_nugget"))), output: ConstItemRef::ItemSlug("iron_ingot"), count: 1 },
    ConstRecipe { id: "iron_nugget_from_ingot", pattern: ConstRecipePattern::Shapeless(&[item("iron_ingot")]), output: ConstItemRef::ItemSlug("iron_nugget"), count: 9 },
    ConstRecipe { id: "gold_ingot_from_nuggets", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("gold_nugget"))), output: ConstItemRef::ItemSlug("gold_ingot"), count: 1 },
    ConstRecipe { id: "gold_nugget_from_ingot", pattern: ConstRecipePattern::Shapeless(&[item("gold_ingot")]), output: ConstItemRef::ItemSlug("gold_nugget"), count: 9 },
    ConstRecipe { id: "copper_ingot_from_nuggets", pattern: ConstRecipePattern::Shaped(shaped_3x3_solid!(item("copper_nugget"))), output: ConstItemRef::ItemSlug("copper_ingot"), count: 1 },
    ConstRecipe { id: "copper_nugget_from_ingot", pattern: ConstRecipePattern::Shapeless(&[item("copper_ingot")]), output: ConstItemRef::ItemSlug("copper_nugget"), count: 9 },
    // --- tools_and_utilities ---
    ConstRecipe { id: "blaze_powder", pattern: ConstRecipePattern::Shapeless(&[item("blaze_rod")]), output: ConstItemRef::ItemSlug("blaze_powder"), count: 2 },
    ConstRecipe {
        id: "glass_bottle",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[Some(blk(BLOCK_GLASS)), None, Some(blk(BLOCK_GLASS)), None, Some(blk(BLOCK_GLASS)), None],
            mirror: true,
        }),
        output: ConstItemRef::ItemSlug("glass_bottle"),
        count: 3,
    },
    ConstRecipe {
        id: "paper",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 1,
            cells: &[Some(blk(BLOCK_SUGARCANE)), Some(blk(BLOCK_SUGARCANE)), Some(blk(BLOCK_SUGARCANE))],
            mirror: true,
        }),
        output: ConstItemRef::ItemSlug("paper"),
        count: 3,
    },
    ConstRecipe { id: "book", pattern: ConstRecipePattern::Shapeless(&[item("paper"), item("paper"), item("paper"), item("leather")]), output: ConstItemRef::ItemSlug("book"), count: 1 },
    ConstRecipe { id: "book_and_quill", pattern: ConstRecipePattern::Shapeless(&[item("book"), item("ink_sac"), item("feather")]), output: ConstItemRef::ItemSlug("book_and_quill"), count: 1 },
    ConstRecipe {
        id: "shears",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 2,
            height: 2,
            cells: &[None, Some(item("iron_ingot")), Some(item("iron_ingot")), None],
            mirror: true,
        }),
        output: ConstItemRef::ItemSlug("shears"),
        count: 1,
    },
    ConstRecipe { id: "flint_and_steel", pattern: ConstRecipePattern::Shapeless(&[item("iron_ingot"), item("flint")]), output: ConstItemRef::ItemSlug("flint_and_steel"), count: 1 },
    ConstRecipe {
        id: "bucket",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[Some(item("iron_ingot")), None, Some(item("iron_ingot")), None, Some(item("iron_ingot")), None],
            mirror: true,
        }),
        output: ConstItemRef::ItemSlug("bucket"),
        count: 1,
    },
    ConstRecipe { id: "wooden_pickaxe", pattern: ConstRecipePattern::Shaped(shaped_pickaxe!(tag(TAG_PLANKS))), output: ConstItemRef::ItemSlug("wooden_pickaxe"), count: 1 },
    ConstRecipe { id: "wooden_axe", pattern: ConstRecipePattern::Shaped(shaped_axe!(tag(TAG_PLANKS))), output: ConstItemRef::ItemSlug("wooden_axe"), count: 1 },
    ConstRecipe { id: "wooden_shovel", pattern: ConstRecipePattern::Shaped(shaped_shovel!(tag(TAG_PLANKS))), output: ConstItemRef::ItemSlug("wooden_shovel"), count: 1 },
    ConstRecipe { id: "wooden_hoe", pattern: ConstRecipePattern::Shaped(shaped_hoe!(tag(TAG_PLANKS))), output: ConstItemRef::ItemSlug("wooden_hoe"), count: 1 },
    ConstRecipe { id: "stone_pickaxe", pattern: ConstRecipePattern::Shaped(shaped_pickaxe!(tag(TAG_STONE_TOOL_MATERIALS))), output: ConstItemRef::ItemSlug("stone_pickaxe"), count: 1 },
    ConstRecipe { id: "stone_axe", pattern: ConstRecipePattern::Shaped(shaped_axe!(tag(TAG_STONE_TOOL_MATERIALS))), output: ConstItemRef::ItemSlug("stone_axe"), count: 1 },
    ConstRecipe { id: "stone_shovel", pattern: ConstRecipePattern::Shaped(shaped_shovel!(tag(TAG_STONE_TOOL_MATERIALS))), output: ConstItemRef::ItemSlug("stone_shovel"), count: 1 },
    ConstRecipe { id: "stone_hoe", pattern: ConstRecipePattern::Shaped(shaped_hoe!(tag(TAG_STONE_TOOL_MATERIALS))), output: ConstItemRef::ItemSlug("stone_hoe"), count: 1 },
    ConstRecipe { id: "copper_pickaxe", pattern: ConstRecipePattern::Shaped(shaped_pickaxe!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_pickaxe"), count: 1 },
    ConstRecipe { id: "copper_axe", pattern: ConstRecipePattern::Shaped(shaped_axe!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_axe"), count: 1 },
    ConstRecipe { id: "copper_shovel", pattern: ConstRecipePattern::Shaped(shaped_shovel!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_shovel"), count: 1 },
    ConstRecipe { id: "copper_hoe", pattern: ConstRecipePattern::Shaped(shaped_hoe!(item("copper_ingot"))), output: ConstItemRef::ItemSlug("copper_hoe"), count: 1 },
    ConstRecipe { id: "iron_pickaxe", pattern: ConstRecipePattern::Shaped(shaped_pickaxe!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_pickaxe"), count: 1 },
    ConstRecipe { id: "iron_axe", pattern: ConstRecipePattern::Shaped(shaped_axe!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_axe"), count: 1 },
    ConstRecipe { id: "iron_shovel", pattern: ConstRecipePattern::Shaped(shaped_shovel!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_shovel"), count: 1 },
    ConstRecipe { id: "iron_hoe", pattern: ConstRecipePattern::Shaped(shaped_hoe!(item("iron_ingot"))), output: ConstItemRef::ItemSlug("iron_hoe"), count: 1 },
    ConstRecipe { id: "golden_pickaxe", pattern: ConstRecipePattern::Shaped(shaped_pickaxe!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_pickaxe"), count: 1 },
    ConstRecipe { id: "golden_axe", pattern: ConstRecipePattern::Shaped(shaped_axe!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_axe"), count: 1 },
    ConstRecipe { id: "golden_shovel", pattern: ConstRecipePattern::Shaped(shaped_shovel!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_shovel"), count: 1 },
    ConstRecipe { id: "golden_hoe", pattern: ConstRecipePattern::Shaped(shaped_hoe!(item("gold_ingot"))), output: ConstItemRef::ItemSlug("golden_hoe"), count: 1 },
    ConstRecipe { id: "diamond_pickaxe", pattern: ConstRecipePattern::Shaped(shaped_pickaxe!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_pickaxe"), count: 1 },
    ConstRecipe { id: "diamond_axe", pattern: ConstRecipePattern::Shaped(shaped_axe!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_axe"), count: 1 },
    ConstRecipe { id: "diamond_shovel", pattern: ConstRecipePattern::Shaped(shaped_shovel!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_shovel"), count: 1 },
    ConstRecipe { id: "diamond_hoe", pattern: ConstRecipePattern::Shaped(shaped_hoe!(item("diamond"))), output: ConstItemRef::ItemSlug("diamond_hoe"), count: 1 },
    // --- workstations ---
    ConstRecipe { id: "chest", pattern: ConstRecipePattern::Shaped(shaped_3x3_ring!(tag(TAG_PLANKS))), output: ConstItemRef::Block(BLOCK_CHEST), count: 1 },
    ConstRecipe { id: "furnace", pattern: ConstRecipePattern::Shaped(shaped_3x3_ring!(tag(TAG_STONE_TOOL_MATERIALS))), output: ConstItemRef::Block(BLOCK_FURNACE), count: 1 },
    ConstRecipe {
        id: "blast_furnace",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(item("iron_ingot")), Some(item("iron_ingot")), Some(item("iron_ingot")),
                Some(item("iron_ingot")), Some(blk(BLOCK_FURNACE)), Some(item("iron_ingot")),
                Some(blk(BLOCK_SMOOTH_STONE)), Some(blk(BLOCK_SMOOTH_STONE)), Some(blk(BLOCK_SMOOTH_STONE)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_BLAST_FURNACE),
        count: 1,
    },
    ConstRecipe {
        id: "smoker",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                None, Some(tag(TAG_LOGS)), None,
                Some(tag(TAG_LOGS)), Some(blk(BLOCK_FURNACE)), Some(tag(TAG_LOGS)),
                None, Some(tag(TAG_LOGS)), None,
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_SMOKER),
        count: 1,
    },
    ConstRecipe {
        id: "enchanting_table",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                None, Some(item("book")), None,
                Some(item("diamond")), Some(blk(BLOCK_OBSIDIAN)), Some(item("diamond")),
                Some(blk(BLOCK_OBSIDIAN)), Some(blk(BLOCK_OBSIDIAN)), Some(blk(BLOCK_OBSIDIAN)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_ENCHANTING_TABLE),
        count: 1,
    },
    ConstRecipe {
        id: "anvil",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(blk(BLOCK_IRON_BLOCK)), Some(blk(BLOCK_IRON_BLOCK)), Some(blk(BLOCK_IRON_BLOCK)),
                None, Some(item("iron_ingot")), None,
                Some(item("iron_ingot")), Some(item("iron_ingot")), Some(item("iron_ingot")),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_ANVIL),
        count: 1,
    },
    ConstRecipe {
        id: "brewing_stand",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[
                None, Some(item("blaze_rod")), None,
                Some(tag(TAG_STONE_TOOL_MATERIALS)), Some(tag(TAG_STONE_TOOL_MATERIALS)), Some(tag(TAG_STONE_TOOL_MATERIALS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_BREWING_STAND),
        count: 1,
    },
    ConstRecipe {
        id: "bookshelf",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
                Some(item("book")), Some(item("book")), Some(item("book")),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_BOOKSHELF),
        count: 1,
    },
    ConstRecipe {
        id: "cartography_table",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 2,
            height: 3,
            cells: &[
                Some(item("paper")), Some(item("paper")),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_CARTOGRAPHY_TABLE),
        count: 1,
    },
    ConstRecipe {
        id: "fletching_table",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 2,
            height: 3,
            cells: &[
                Some(item("flint")), Some(item("flint")),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_FLETCHING_TABLE),
        count: 1,
    },
    ConstRecipe {
        id: "smithing_table",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 2,
            height: 3,
            cells: &[
                Some(item("iron_ingot")), Some(item("iron_ingot")),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_SMITHING_TABLE),
        count: 1,
    },
    ConstRecipe {
        id: "loom",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 2,
            height: 2,
            cells: &[
                Some(item("string")), Some(item("string")),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_LOOM),
        count: 1,
    },
    ConstRecipe {
        id: "stonecutter",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[
                None, Some(item("iron_ingot")), None,
                Some(blk(BLOCK_STONE)), Some(blk(BLOCK_STONE)), Some(blk(BLOCK_STONE)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_STONECUTTER),
        count: 1,
    },
    ConstRecipe {
        id: "grindstone",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 2,
            cells: &[
                Some(item("stick")), Some(blk(BLOCK_SMOOTH_STONE)), Some(item("stick")),
                Some(tag(TAG_PLANKS)), None, Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_GRINDSTONE),
        count: 1,
    },
    ConstRecipe {
        id: "lectern",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
                None, Some(blk(BLOCK_BOOKSHELF)), None,
                None, Some(tag(TAG_PLANKS)), None,
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_LECTERN),
        count: 1,
    },
    ConstRecipe {
        id: "barrel",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(tag(TAG_PLANKS)), Some(item("stick")), Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), None, Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), Some(item("stick")), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_BARREL),
        count: 1,
    },
    ConstRecipe {
        id: "composter",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(tag(TAG_PLANKS)), None, Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), None, Some(tag(TAG_PLANKS)),
                Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)), Some(tag(TAG_PLANKS)),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_COMPOSTER),
        count: 1,
    },
    ConstRecipe {
        id: "cauldron",
        pattern: ConstRecipePattern::Shaped(ConstShapedPattern {
            width: 3,
            height: 3,
            cells: &[
                Some(item("iron_ingot")), None, Some(item("iron_ingot")),
                Some(item("iron_ingot")), None, Some(item("iron_ingot")),
                Some(item("iron_ingot")), Some(item("iron_ingot")), Some(item("iron_ingot")),
            ],
            mirror: true,
        }),
        output: ConstItemRef::Block(BLOCK_CAULDRON),
        count: 1,
    },
];
