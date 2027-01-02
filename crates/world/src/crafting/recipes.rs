use std::sync::OnceLock;

use crate::{
    BLOCK_AIR, ConstIngredient, ConstItemRef, ConstRecipePattern, ItemKind, RECIPES, SLUG_INDEX,
    SlotStack, lookup_slug,
};

use super::MAX_CRAFTING_SLOTS;

/// Alias matching the ROM-backed `RecipeBook` naming while preserving existing `RecipeRegistry` callers.
pub type RecipeBook = RecipeRegistry;

/// Resolved ingredient matcher: either one exact block/item or any member of a recipe tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ingredient {
    Exact(ItemKind),
    AnyOf(Vec<ItemKind>),
}

impl Ingredient {
    #[inline]
    pub fn matches(&self, kind: ItemKind) -> bool {
        match self {
            Self::Exact(expected) => *expected == kind,
            Self::AnyOf(allowed) => allowed.contains(&kind),
        }
    }
}

/// Bounding-box-trimmed shaped pattern (dimensions 1..=3 by 1..=3, row-major).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapedPattern {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<Option<Ingredient>>,
    pub mirror: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecipePattern {
    Shaped(ShapedPattern),
    /// Positionless multiset of ingredients (matches regardless of slot placement in 2x2 or 3x3).
    Shapeless(Vec<Ingredient>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub id: String,
    pub pattern: RecipePattern,
    pub output: SlotStack,
}

fn resolve_const_item_ref(r: ConstItemRef) -> ItemKind {
    match r {
        ConstItemRef::Block(id) => ItemKind::Block(id),
        ConstItemRef::ItemSlug(slug) => {
            let rom_id = lookup_slug(SLUG_INDEX, slug)
                .filter(|id| id.is_item())
                .unwrap_or_else(|| panic!("Unknown item slug '{slug}' in defs::RECIPES"));
            ItemKind::Item(rom_id.0)
        }
    }
}

fn rom_recipes() -> &'static [Recipe] {
    // WHY: `Recipe` owns `String`/`Vec` fields, so materializing once from `defs::RECIPES`
    // keeps `RecipeRegistry::new()` O(1) with zero `std::fs` reads or `serde_json` parsing.
    static ROM_RECIPES: OnceLock<Box<[Recipe]>> = OnceLock::new();
    ROM_RECIPES.get_or_init(|| {
        RECIPES
            .iter()
            .map(|r| {
                let pattern = match r.pattern {
                    ConstRecipePattern::Shaped(shaped) => RecipePattern::Shaped(ShapedPattern {
                        width: shaped.width,
                        height: shaped.height,
                        cells: shaped
                            .cells
                            .iter()
                            .map(|cell| cell.map(const_ingredient_to_owned))
                            .collect(),
                        mirror: shaped.mirror,
                    }),
                    ConstRecipePattern::Shapeless(ings) => RecipePattern::Shapeless(
                        ings.iter().copied().map(const_ingredient_to_owned).collect(),
                    ),
                };
                Recipe {
                    id: r.id.to_owned(),
                    pattern,
                    output: SlotStack {
                        kind: resolve_const_item_ref(r.output),
                        count: r.count,
                        flags: 0,
                        extra: None,
                    },
                }
            })
            .collect::<Vec<_>>()
            .into_boxed_slice()
    })
}

fn const_ingredient_to_owned(ing: ConstIngredient) -> Ingredient {
    match ing {
        ConstIngredient::Exact(item_ref) => Ingredient::Exact(resolve_const_item_ref(item_ref)),
        ConstIngredient::AnyOf(slice) => Ingredient::AnyOf(slice.to_vec()),
    }
}

/// Immutable recipe registry backed by `.rodata` (`defs::RECIPES`).
#[derive(Clone, Debug)]
pub struct RecipeRegistry {
    pub recipes: Vec<Recipe>,
    is_rom: bool,
}

impl Default for RecipeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl RecipeRegistry {
    /// Constructs a zero-`fs`, O(1) recipe registry backed by `defs::RECIPES`.
    pub fn new() -> Self {
        Self {
            recipes: Vec::new(),
            is_rom: true,
        }
    }

    pub fn from_recipes(recipes: Vec<Recipe>) -> Self {
        Self {
            recipes,
            is_rom: false,
        }
    }

    /// Matches a live `width x height` crafting grid (`2x2` or `3x3`) against all recipes:
    /// - Shaped patterns match anywhere inside the grid (trimmed bounding box) and horizontally mirrored when enabled.
    /// - Shapeless patterns match positionlessly via exact bipartite matching (handles overlapping tags).
    pub fn match_grid(
        &self,
        width: usize,
        height: usize,
        slots: &[Option<SlotStack>],
    ) -> Option<&Recipe> {
        debug_assert!((1..=3).contains(&width) && (1..=3).contains(&height));
        let active_len = (width * height).min(slots.len());

        let mut min_r = height;
        let mut max_r = 0usize;
        let mut min_c = width;
        let mut max_c = 0usize;
        let mut present = [ItemKind::Block(BLOCK_AIR); MAX_CRAFTING_SLOTS];
        let mut present_len = 0usize;

        for r in 0..height {
            for c in 0..width {
                let idx = r * width + c;
                if idx < active_len
                    && let Some(stack) = slots[idx]
                {
                    min_r = min_r.min(r);
                    max_r = max_r.max(r);
                    min_c = min_c.min(c);
                    max_c = max_c.max(c);
                    present[present_len] = stack.kind;
                    present_len += 1;
                }
            }
        }

        if present_len == 0 {
            return None;
        }

        let box_w = max_c - min_c + 1;
        let box_h = max_r - min_r + 1;
        let present_slice = &present[..present_len];

        let active_recipes = if self.is_rom {
            rom_recipes()
        } else {
            self.recipes.as_slice()
        };
        for recipe in active_recipes {
            match &recipe.pattern {
                RecipePattern::Shaped(shaped) => {
                    if shaped.width != box_w || shaped.height != box_h {
                        continue;
                    }
                    let matches_oriented = |flipped: bool| -> bool {
                        for r in 0..box_h {
                            for c in 0..box_w {
                                let rc = if flipped { box_w - 1 - c } else { c };
                                let expected = &shaped.cells[r * box_w + rc];
                                let actual = slots[(min_r + r) * width + (min_c + c)];
                                match (expected, actual) {
                                    (None, None) => {}
                                    (Some(ing), Some(stack)) if ing.matches(stack.kind) => {}
                                    _ => return false,
                                }
                            }
                        }
                        true
                    };
                    if matches_oriented(false) || (shaped.mirror && matches_oriented(true)) {
                        return Some(recipe);
                    }
                }
                RecipePattern::Shapeless(ingredients) => {
                    if ingredients.len() == present_len
                        && match_shapeless_bt(ingredients, present_slice, 0, 0)
                    {
                        return Some(recipe);
                    }
                }
            }
        }

        None
    }
}

fn match_shapeless_bt(
    ingredients: &[Ingredient],
    present: &[ItemKind],
    ing_idx: usize,
    used_mask: u16,
) -> bool {
    if ing_idx == ingredients.len() {
        return true;
    }
    let ing = &ingredients[ing_idx];
    for (slot_i, &kind) in present.iter().enumerate() {
        let bit = 1u16 << slot_i;
        if (used_mask & bit) == 0
            && ing.matches(kind)
            && match_shapeless_bt(ingredients, present, ing_idx + 1, used_mask | bit)
        {
            return true;
        }
    }
    false
}
