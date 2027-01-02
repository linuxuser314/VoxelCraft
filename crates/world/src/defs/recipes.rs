//! Compile-time `.rodata` crafting recipe table schema and entries.

use crate::ItemKind;

/// Static ingredient matcher referencing either a single item/block or a tag slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstIngredient {
    Exact(ItemKind),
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
    pub output: ItemKind,
    pub count: u8,
}

// WIP: `assets/recipes/{armor,building,combat,food,storage_blocks,tools_and_utilities,workstations}.json`
// were not present in `dumpOne.txt`; populate `RECIPES` directly once those JSON files are provided.
pub const RECIPES: &[ConstRecipe] = &[];
