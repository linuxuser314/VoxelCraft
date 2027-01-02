#[cfg(not(target_arch = "wasm32"))]
use serde::Deserialize;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::{HashMap, HashSet};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::sync::OnceLock;

use crate::{
    BLOCK_AIR, ConstIngredient, ConstRecipePattern, ItemKind, RECIPES, SlotStack,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::{BlockRegistry, ItemRegistry};

use super::MAX_CRAFTING_SLOTS;

// KEEP: Retained for backwards compatibility with any single-file recipe callers or tests.
pub const RECIPES_JSON_PATH: &str = "assets/recipes.json";
pub const RECIPES_DIR_PATH: &str = "assets/recipes";

/// Alias matching the ROM-backed `RecipeBook` naming while preserving existing `RecipeRegistry` callers.
pub type RecipeBook = RecipeRegistry;

#[derive(Debug, Deserialize)]
struct RawRecipeManifest {
    files: Vec<String>,
}

fn default_result_count() -> u8 {
    1
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct RawRecipesFile {
    #[serde(default)]
    tags: HashMap<String, Vec<String>>,
    #[serde(default)]
    recipes: Vec<RawRecipeDef>,
}

#[derive(Debug, Deserialize)]
struct RawRecipeResult {
    item: String,
    #[serde(default = "default_result_count")]
    count: u8,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawShapelessIngredient {
    Single(String),
    Counted { item: String, count: u8 },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum RawRecipeDef {
    Shaped {
        id: String,
        pattern: Vec<String>,
        key: HashMap<String, String>,
        #[serde(default = "default_true")]
        mirror: bool,
        result: RawRecipeResult,
    },
    Shapeless {
        id: String,
        ingredients: Vec<RawShapelessIngredient>,
        result: RawRecipeResult,
    },
}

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
                        kind: r.output,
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
        ConstIngredient::Exact(kind) => Ingredient::Exact(kind),
        ConstIngredient::AnyOf(slice) => Ingredient::AnyOf(slice.to_vec()),
    }
}

/// Immutable recipe registry backed by `.rodata` (`defs::RECIPES`) by default,
/// with optional native JSON override via `load_from_dir` / `load_from_file`.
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

    /// Loads a multi-file recipe directory driven by `<dir>/manifest.json`.
    /// Merges all `tags` first so every category file can reference shared `#<tag>` entries,
    /// and rejects duplicate recipe IDs or conflicting tag definitions.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_dir<P: AsRef<Path>>(
        dir: P,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> Self {
        let dir = dir.as_ref();
        let manifest_path = dir.join("manifest.json");
        let manifest_raw = fs::read_to_string(&manifest_path).unwrap_or_else(|e| {
            panic!(
                "Required recipe manifest '{}' could not be read: {e}",
                manifest_path.display()
            )
        });
        let manifest: RawRecipeManifest = serde_json::from_str(&manifest_raw).unwrap_or_else(|e| {
            panic!(
                "Failed to parse recipe manifest '{}': {e}",
                manifest_path.display()
            )
        });

        let mut parsed_files = Vec::with_capacity(manifest.files.len());
        for filename in &manifest.files {
            let file_path = dir.join(filename);
            let raw = fs::read_to_string(&file_path).unwrap_or_else(|e| {
                panic!(
                    "Required recipe file '{}' could not be read: {e}",
                    file_path.display()
                )
            });
            let parsed: RawRecipesFile = serde_json::from_str(&raw).unwrap_or_else(|e| {
                panic!("Failed to parse recipe JSON '{}': {e}", file_path.display())
            });
            parsed_files.push((file_path, parsed));
        }

        Self::from_parsed_files(parsed_files, blocks, items)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_file<P: AsRef<Path>>(
        path: P,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> Self {
        let path = path.as_ref().to_path_buf();
        let raw = fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "Required recipe registry file '{}' could not be read: {e}",
                path.display()
            )
        });
        let parsed: RawRecipesFile = serde_json::from_str(&raw).unwrap_or_else(|e| {
            panic!(
                "Failed to parse recipe registry JSON '{}': {e}",
                path.display()
            )
        });
        Self::from_parsed_files(vec![(path, parsed)], blocks, items)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn from_parsed_files(
        files: Vec<(std::path::PathBuf, RawRecipesFile)>,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> Self {
        // WHY: Resolve and merge tags across every file before parsing recipes so category
        // files can freely reference tags defined in tags.json regardless of manifest order.
        let mut resolved_tags: HashMap<String, Vec<ItemKind>> = HashMap::new();
        for (path, parsed) in &files {
            for (tag_name, entries) in &parsed.tags {
                assert!(
                    !entries.is_empty(),
                    "Recipe tag '#{tag_name}' in '{}' must not be empty",
                    path.display()
                );
                let mut kinds = Vec::with_capacity(entries.len());
                for entry in entries {
                    let kind = parse_item_kind(entry, blocks, items).unwrap_or_else(|| {
                        panic!(
                            "Unknown block/item '{entry}' in tag '#{tag_name}' in '{}'",
                            path.display()
                        )
                    });
                    if !kinds.contains(&kind) {
                        kinds.push(kind);
                    }
                }
                if resolved_tags.insert(tag_name.clone(), kinds).is_some() {
                    panic!(
                        "Duplicate recipe tag '#{tag_name}' defined in '{}'",
                        path.display()
                    );
                }
            }
        }

        let mut recipes = Vec::new();
        let mut seen_ids = HashSet::new();
        for (path, parsed) in files {
            for raw_recipe in parsed.recipes {
                let recipe = match raw_recipe {
                    RawRecipeDef::Shaped {
                        id,
                        pattern,
                        key,
                        mirror,
                        result,
                    } => {
                        let output = parse_result(&id, &result, blocks, items, &path);
                        let shaped = parse_shaped_pattern(
                            &id,
                            &pattern,
                            &key,
                            mirror,
                            &resolved_tags,
                            blocks,
                            items,
                            &path,
                        );
                        Recipe {
                            id,
                            pattern: RecipePattern::Shaped(shaped),
                            output,
                        }
                    }
                    RawRecipeDef::Shapeless {
                        id,
                        ingredients,
                        result,
                    } => {
                        let output = parse_result(&id, &result, blocks, items, &path);
                        let mut expanded = Vec::new();
                        for ing in &ingredients {
                            let (spec, count) = match ing {
                                RawShapelessIngredient::Single(s) => (s.as_str(), 1u8),
                                RawShapelessIngredient::Counted { item, count } => {
                                    assert!(
                                        *count >= 1,
                                        "Shapeless recipe '{id}' in '{}' has 0-count ingredient '{item}'",
                                        path.display()
                                    );
                                    (item.as_str(), *count)
                                }
                            };
                            let resolved =
                                parse_ingredient(spec, &resolved_tags, blocks, items)
                                    .unwrap_or_else(|| {
                                        panic!(
                                            "Unknown ingredient '{spec}' in shapeless recipe '{id}' in '{}'",
                                            path.display()
                                        )
                                    });
                            for _ in 0..count {
                                expanded.push(resolved.clone());
                            }
                        }
                        assert!(
                            !expanded.is_empty() && expanded.len() <= MAX_CRAFTING_SLOTS,
                            "Shapeless recipe '{id}' in '{}' must have 1..={MAX_CRAFTING_SLOTS} ingredients",
                            path.display()
                        );
                        Recipe {
                            id,
                            pattern: RecipePattern::Shapeless(expanded),
                            output,
                        }
                    }
                };
                assert!(
                    seen_ids.insert(recipe.id.clone()),
                    "Duplicate recipe id '{}' in '{}'",
                    recipe.id,
                    path.display()
                );
                recipes.push(recipe);
            }
        }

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

#[cfg(not(target_arch = "wasm32"))]
fn parse_item_kind(spec: &str, blocks: &BlockRegistry, items: &ItemRegistry) -> Option<ItemKind> {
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

#[cfg(not(target_arch = "wasm32"))]
fn parse_ingredient(
    spec: &str,
    tags: &HashMap<String, Vec<ItemKind>>,
    blocks: &BlockRegistry,
    items: &ItemRegistry,
) -> Option<Ingredient> {
    if let Some(tag_name) = spec.strip_prefix('#') {
        tags.get(tag_name).cloned().map(Ingredient::AnyOf)
    } else {
        parse_item_kind(spec, blocks, items).map(Ingredient::Exact)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_result(
    recipe_id: &str,
    result: &RawRecipeResult,
    blocks: &BlockRegistry,
    items: &ItemRegistry,
    path: &Path,
) -> SlotStack {
    let kind = parse_item_kind(&result.item, blocks, items).unwrap_or_else(|| {
        panic!(
            "Unknown result '{}' in recipe '{recipe_id}' in '{}'",
            result.item,
            path.display()
        )
    });
    let max_stack = kind.max_stack(items);
    assert!(
        result.count >= 1 && result.count <= max_stack,
        "Invalid result count {} (max {max_stack}) in recipe '{recipe_id}' in '{}'",
        result.count,
        path.display()
    );
    SlotStack {
        kind,
        count: result.count,
        flags: 0,
        extra: None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn parse_shaped_pattern(
    recipe_id: &str,
    pattern: &[String],
    key: &HashMap<String, String>,
    mirror: bool,
    tags: &HashMap<String, Vec<ItemKind>>,
    blocks: &BlockRegistry,
    items: &ItemRegistry,
    path: &Path,
) -> ShapedPattern {
    assert!(
        !pattern.is_empty() && pattern.len() <= 3,
        "Shaped recipe '{recipe_id}' in '{}' must have 1..=3 rows",
        path.display()
    );

    let mut char_key: HashMap<char, Ingredient> = HashMap::new();
    for (k, spec) in key {
        let mut chars = k.chars();
        let ch = chars.next().unwrap_or_else(|| {
            panic!(
                "Empty key symbol in shaped recipe '{recipe_id}' in '{}'",
                path.display()
            )
        });
        assert!(
            chars.next().is_none() && ch != ' ',
            "Key symbol '{k}' in shaped recipe '{recipe_id}' in '{}' must be a single non-space character",
            path.display()
        );
        let ing = parse_ingredient(spec, tags, blocks, items).unwrap_or_else(|| {
            panic!(
                "Unknown ingredient '{spec}' for key '{ch}' in shaped recipe '{recipe_id}' in '{}'",
                path.display()
            )
        });
        char_key.insert(ch, ing);
    }

    let raw_h = pattern.len();
    let raw_w = pattern
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0);
    assert!(
        (1..=3).contains(&raw_w),
        "Shaped recipe '{recipe_id}' in '{}' must have row width 1..=3",
        path.display()
    );

    let mut raw_grid: Vec<Option<Ingredient>> = vec![None; raw_w * raw_h];
    let mut min_r = raw_h;
    let mut max_r = 0usize;
    let mut min_c = raw_w;
    let mut max_c = 0usize;
    let mut any_non_empty = false;

    for (r, row) in pattern.iter().enumerate() {
        for (c, ch) in row.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let ing = char_key.get(&ch).cloned().unwrap_or_else(|| {
                panic!(
                    "Symbol '{ch}' in pattern of shaped recipe '{recipe_id}' in '{}' is missing from key",
                    path.display()
                )
            });
            raw_grid[r * raw_w + c] = Some(ing);
            min_r = min_r.min(r);
            max_r = max_r.max(r);
            min_c = min_c.min(c);
            max_c = max_c.max(c);
            any_non_empty = true;
        }
    }

    assert!(
        any_non_empty,
        "Shaped recipe '{recipe_id}' in '{}' cannot have an all-blank pattern",
        path.display()
    );

    // Trim empty outer rows & columns so shaped recipes float freely anywhere inside 2x2 or 3x3.
    let width = max_c - min_c + 1;
    let height = max_r - min_r + 1;
    let mut cells = Vec::with_capacity(width * height);
    for r in min_r..=max_r {
        for c in min_c..=max_c {
            cells.push(raw_grid[r * raw_w + c].clone());
        }
    }

    ShapedPattern {
        width,
        height,
        cells,
        mirror,
    }
}
