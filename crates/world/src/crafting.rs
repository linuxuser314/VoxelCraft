use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::{
    BLOCK_AIR, BlockRegistry, GameMode, HOTBAR_SLOTS, INVENTORY_SLOTS, ItemKind, ItemRegistry,
    PlayerInventory, SlotClickAction, SlotDelta, SlotStack,
};

pub const RECIPES_JSON_PATH: &str = "assets/recipes.json";
pub const CRAFTING_2X2_SLOTS: usize = 4;
pub const CRAFTING_3X3_SLOTS: usize = 9;
pub const MAX_CRAFTING_SLOTS: usize = 9;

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

/// Immutable recipe registry loaded from `assets/recipes.json`.
#[derive(Clone, Debug, Default)]
pub struct RecipeRegistry {
    pub recipes: Vec<Recipe>,
}

impl RecipeRegistry {
    pub fn from_recipes(recipes: Vec<Recipe>) -> Self {
        Self { recipes }
    }

    pub fn load_from_file<P: AsRef<Path>>(
        path: P,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> Self {
        let path = path.as_ref();
        let raw = fs::read_to_string(path).unwrap_or_else(|e| {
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

        // Resolve tags first so recipe definitions can reference `#<tag>`.
        let mut resolved_tags: HashMap<String, Vec<ItemKind>> = HashMap::new();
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
            resolved_tags.insert(tag_name.clone(), kinds);
        }

        let mut recipes = Vec::with_capacity(parsed.recipes.len());
        for raw_recipe in parsed.recipes {
            match raw_recipe {
                RawRecipeDef::Shaped {
                    id,
                    pattern,
                    key,
                    mirror,
                    result,
                } => {
                    let output = parse_result(&id, &result, blocks, items, path);
                    let shaped = parse_shaped_pattern(
                        &id,
                        &pattern,
                        &key,
                        mirror,
                        &resolved_tags,
                        blocks,
                        items,
                        path,
                    );
                    recipes.push(Recipe {
                        id,
                        pattern: RecipePattern::Shaped(shaped),
                        output,
                    });
                }
                RawRecipeDef::Shapeless {
                    id,
                    ingredients,
                    result,
                } => {
                    let output = parse_result(&id, &result, blocks, items, path);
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
                            parse_ingredient(spec, &resolved_tags, blocks, items).unwrap_or_else(
                                || {
                                    panic!(
                                        "Unknown ingredient '{spec}' in shapeless recipe '{id}' in '{}'",
                                        path.display()
                                    )
                                },
                            );
                        for _ in 0..count {
                            expanded.push(resolved.clone());
                        }
                    }
                    assert!(
                        !expanded.is_empty() && expanded.len() <= MAX_CRAFTING_SLOTS,
                        "Shapeless recipe '{id}' in '{}' must have 1..={MAX_CRAFTING_SLOTS} ingredients",
                        path.display()
                    );
                    recipes.push(Recipe {
                        id,
                        pattern: RecipePattern::Shapeless(expanded),
                        output,
                    });
                }
            }
        }

        Self { recipes }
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
        debug_assert!(width >= 1 && width <= 3 && height >= 1 && height <= 3);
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
                if idx < active_len {
                    if let Some(stack) = slots[idx] {
                        min_r = min_r.min(r);
                        max_r = max_r.max(r);
                        min_c = min_c.min(c);
                        max_c = max_c.max(c);
                        present[present_len] = stack.kind;
                        present_len += 1;
                    }
                }
            }
        }

        if present_len == 0 {
            return None;
        }

        let box_w = max_c - min_c + 1;
        let box_h = max_r - min_r + 1;
        let present_slice = &present[..present_len];

        for recipe in &self.recipes {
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

fn parse_item_kind(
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
    }
}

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

/// Active crafting context: either the 2x2 inventory grid or a 3x3 world crafting table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftingMode {
    Inventory2x2,
    Table3x3 { pos: [i32; 3] },
}

impl CraftingMode {
    #[inline]
    pub const fn dims(self) -> (usize, usize) {
        match self {
            Self::Inventory2x2 => (2, 2),
            Self::Table3x3 { .. } => (3, 3),
        }
    }
}

/// Authoritative snapshot of the active crafting grid sent from server to client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftingSnapshot {
    pub mode: CraftingMode,
    pub slots: [Option<SlotStack>; MAX_CRAFTING_SLOTS],
    pub output: Option<SlotStack>,
}

impl CraftingSnapshot {
    pub const fn empty_2x2() -> Self {
        Self {
            mode: CraftingMode::Inventory2x2,
            slots: [None; MAX_CRAFTING_SLOTS],
            output: None,
        }
    }

    #[inline]
    pub fn slot(&self, idx: usize) -> Option<SlotStack> {
        self.slots.get(idx).copied().flatten()
    }
}

/// Distribution strategy for Minecraft-style drag-to-distribute across container slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragDistributeMode {
    /// Left-mouse drag: splits the cursor stack evenly across targeted slots, keeping remainder on cursor.
    EvenSplit,
    /// Right-mouse drag: places 1 item into each targeted slot in drag order until cursor is depleted.
    SingleEach,
}

/// Identifies a writable slot across player inventory (`0..36`), crafting grids (`0..4`/`0..9`),
/// and unified block/entity containers (`0..N`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerSlot {
    Inventory(u8),
    CraftingInput(u8),
    Container(u8),
}

/// Result of executing a click or drag-distribute against crafting/inventory slots.
#[derive(Clone, Debug, Default)]
pub struct CraftingActionResult {
    pub crafting_changed: bool,
    pub inventory_changed: bool,
    pub inventory_deltas: Vec<SlotDelta>,
}

/// Server-authoritative crafting grid state and manipulation engine (supports 2x2 and 3x3).
#[derive(Clone, Debug)]
pub struct CraftingGrid {
    width: usize,
    height: usize,
    slots: [Option<SlotStack>; MAX_CRAFTING_SLOTS],
    output: Option<SlotStack>,
}

impl Default for CraftingGrid {
    fn default() -> Self {
        Self::new_2x2()
    }
}

impl CraftingGrid {
    pub fn new_2x2() -> Self {
        Self {
            width: 2,
            height: 2,
            slots: [None; MAX_CRAFTING_SLOTS],
            output: None,
        }
    }

    pub fn new_3x3() -> Self {
        Self {
            width: 3,
            height: 3,
            slots: [None; MAX_CRAFTING_SLOTS],
            output: None,
        }
    }

    pub fn reset_to_2x2(&mut self) {
        self.width = 2;
        self.height = 2;
        self.slots = [None; MAX_CRAFTING_SLOTS];
        self.output = None;
    }

    pub fn reset_to_3x3(&mut self) {
        self.width = 3;
        self.height = 3;
        self.slots = [None; MAX_CRAFTING_SLOTS];
        self.output = None;
    }

    #[inline]
    pub fn width(&self) -> usize {
        self.width
    }

    #[inline]
    pub fn height(&self) -> usize {
        self.height
    }

    #[inline]
    pub fn slot_count(&self) -> usize {
        self.width * self.height
    }

    #[inline]
    pub fn slot(&self, idx: usize) -> Option<SlotStack> {
        if idx < self.slot_count() {
            self.slots[idx]
        } else {
            None
        }
    }

    #[inline]
    pub fn output(&self) -> Option<SlotStack> {
        self.output
    }

    pub fn snapshot(&self, mode: CraftingMode) -> CraftingSnapshot {
        CraftingSnapshot {
            mode,
            slots: self.slots,
            output: self.output,
        }
    }

    pub fn recompute_output(&mut self, recipes: &RecipeRegistry) {
        let len = self.slot_count();
        self.output = recipes
            .match_grid(self.width, self.height, &self.slots[..len])
            .map(|r| r.output);
    }

    /// Handles a player click/hotkey on crafting input slot `0..slot_count()`.
    pub fn click_input_slot(
        &mut self,
        slot_idx: u8,
        action: SlotClickAction,
        inventory: &mut PlayerInventory,
        mode: GameMode,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> CraftingActionResult {
        let mut res = CraftingActionResult::default();
        let idx = slot_idx as usize;
        if mode == GameMode::Spectator || idx >= self.slot_count() {
            return res;
        }

        let prev_slot = self.slots[idx];
        let prev_cursor = inventory.cursor();
        let prev_output = self.output;

        match action {
            SlotClickAction::Left => match (prev_cursor, prev_slot) {
                (None, None) => {}
                (None, Some(slot_stack)) => {
                    self.slots[idx] = None;
                    inventory.set_cursor(Some(slot_stack));
                }
                (Some(cur), None) => {
                    self.slots[idx] = Some(cur);
                    inventory.set_cursor(None);
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.kind == slot_stack.kind {
                        let max = cur.kind.max_stack(items);
                        let space = max.saturating_sub(slot_stack.count);
                        if space > 0 {
                            let add = cur.count.min(space);
                            slot_stack.count += add;
                            self.slots[idx] = Some(slot_stack);
                            inventory.set_cursor(SlotStack::new(cur.kind, cur.count - add));
                        }
                    } else {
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
                    self.slots[idx] = Some(SlotStack {
                        kind: cur.kind,
                        count: 1,
                    });
                    inventory.set_cursor(SlotStack::new(cur.kind, cur.count - 1));
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.kind == slot_stack.kind {
                        let max = cur.kind.max_stack(items);
                        if slot_stack.count < max {
                            slot_stack.count += 1;
                            self.slots[idx] = Some(slot_stack);
                            inventory.set_cursor(SlotStack::new(cur.kind, cur.count - 1));
                        }
                    } else {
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
                    if hb_stack != prev_slot {
                        self.slots[idx] = hb_stack;
                        if let Some(delta) = inventory.set_slot(hb, prev_slot) {
                            res.inventory_deltas.push(delta);
                            res.inventory_changed = true;
                        }
                    }
                }
            }
        }

        if self.slots[idx] != prev_slot {
            self.recompute_output(recipes);
            res.crafting_changed = true;
        } else if self.output != prev_output {
            res.crafting_changed = true;
        }

        if inventory.cursor() != prev_cursor {
            res.inventory_changed = true;
        }

        res
    }

    /// Handles a player click/hotkey on the take-only crafting result slot (dupe-proof).
    pub fn click_output_slot(
        &mut self,
        action: SlotClickAction,
        inventory: &mut PlayerInventory,
        mode: GameMode,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> CraftingActionResult {
        let mut res = CraftingActionResult::default();
        if mode == GameMode::Spectator {
            return res;
        }
        let Some(initial_out) = self.output else {
            return res;
        };

        match action {
            SlotClickAction::Left | SlotClickAction::Right => {
                let next_cursor = match inventory.cursor() {
                    None => Some(initial_out),
                    Some(cur) if cur.kind == initial_out.kind => {
                        let max = cur.kind.max_stack(items) as u16;
                        let combined = cur.count as u16 + initial_out.count as u16;
                        if combined <= max {
                            Some(SlotStack {
                                kind: cur.kind,
                                count: combined as u8,
                            })
                        } else {
                            None
                        }
                    }
                    Some(_) => None,
                };

                if let Some(new_cur) = next_cursor {
                    inventory.set_cursor(Some(new_cur));
                    self.consume_one_craft(recipes);
                    res.inventory_changed = true;
                    res.crafting_changed = true;
                }
            }
            SlotClickAction::ShiftLeft => {
                let mut raw_deltas = Vec::new();
                let mut crafted_any = false;
                // WHY: Cap loop iterations at 64 (max single-slot stack size) and require
                // `can_fit_exact` before consuming inputs so shift-craft never loses items.
                for _ in 0..64 {
                    let Some(out) = self.output else {
                        break;
                    };
                    if out.kind != initial_out.kind
                        || !inventory.can_fit_exact(out.kind, out.count, items)
                    {
                        break;
                    }
                    let (leftover, deltas) =
                        inventory.insert_stack(out.kind, out.count as u16, items);
                    debug_assert_eq!(leftover, 0);
                    raw_deltas.extend(deltas);
                    self.consume_one_craft(recipes);
                    crafted_any = true;
                }
                if crafted_any {
                    res.inventory_deltas = dedup_slot_deltas(inventory, raw_deltas);
                    res.inventory_changed = true;
                    res.crafting_changed = true;
                }
            }
            SlotClickAction::SwapHotbar(hotbar_idx) => {
                let hb = hotbar_idx as usize;
                if hb < HOTBAR_SLOTS && inventory.slot(hb).is_none() {
                    if let Some(delta) = inventory.set_slot(hb, Some(initial_out)) {
                        self.consume_one_craft(recipes);
                        res.inventory_deltas.push(delta);
                        res.inventory_changed = true;
                        res.crafting_changed = true;
                    }
                }
            }
            SlotClickAction::Middle => {
                if mode == GameMode::Creative && inventory.cursor().is_none() {
                    let max = initial_out.kind.max_stack(items);
                    inventory.set_cursor(Some(SlotStack {
                        kind: initial_out.kind,
                        count: max,
                    }));
                    res.inventory_changed = true;
                }
            }
        }

        res
    }

    /// Server-authoritative drag-to-distribute from the held cursor across any ordered set of
    /// player inventory and crafting input slots (strictly item-conserving and dupe-proof).
    pub fn apply_drag_distribute(
        &mut self,
        drag_mode: DragDistributeMode,
        targets: &[ContainerSlot],
        inventory: &mut PlayerInventory,
        game_mode: GameMode,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> CraftingActionResult {
        let mut res = CraftingActionResult::default();
        if game_mode == GameMode::Spectator || targets.is_empty() {
            return res;
        }
        let Some(cursor) = inventory.cursor() else {
            return res;
        };

        let max_stack = cursor.kind.max_stack(items);
        let craft_len = self.slot_count();

        // Deduplicate & validate targets in drag order (capped at total unique container slots).
        let mut valid: Vec<ContainerSlot> = Vec::with_capacity(targets.len().min(INVENTORY_SLOTS + MAX_CRAFTING_SLOTS));
        for &target in targets {
            if valid.contains(&target) {
                continue;
            }
            let current = match target {
                ContainerSlot::Inventory(idx) if (idx as usize) < INVENTORY_SLOTS => {
                    inventory.slot(idx as usize)
                }
                ContainerSlot::CraftingInput(idx) if (idx as usize) < craft_len => {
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
                ContainerSlot::CraftingInput(idx) => {
                    self.slots[idx as usize].map_or(0, |s| s.count)
                }
                ContainerSlot::Container(_) => continue,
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
                ContainerSlot::CraftingInput(idx) => {
                    self.slots[idx as usize] = next_stack;
                    res.crafting_changed = true;
                }
                ContainerSlot::Container(_) => continue,
            }
            remaining -= add;
        }

        if remaining != cursor.count {
            inventory.set_cursor(SlotStack::new(cursor.kind, remaining));
            res.inventory_changed = true;
        }
        if res.crafting_changed {
            self.recompute_output(recipes);
        }
        if !raw_deltas.is_empty() {
            res.inventory_deltas = dedup_slot_deltas(inventory, raw_deltas);
        }

        res
    }

    /// Returns every occupied crafting grid slot back into `inventory`, collecting any
    /// overflow stacks that should be dropped into the world when closing the screen.
    pub fn clear_into_inventory(
        &mut self,
        inventory: &mut PlayerInventory,
        items: &ItemRegistry,
    ) -> (Vec<(ItemKind, u8)>, Vec<SlotDelta>, bool) {
        let mut overflow = Vec::new();
        let mut raw_deltas = Vec::new();
        let mut grid_changed = self.output.take().is_some();

        for idx in 0..MAX_CRAFTING_SLOTS {
            if let Some(stack) = self.slots[idx].take() {
                grid_changed = true;
                let (leftover, deltas) =
                    inventory.insert_stack(stack.kind, stack.count as u16, items);
                raw_deltas.extend(deltas);
                if leftover > 0 {
                    overflow.push((stack.kind, leftover.min(u8::MAX as u16) as u8));
                }
            }
        }

        let deltas = dedup_slot_deltas(inventory, raw_deltas);
        (overflow, deltas, grid_changed)
    }

    fn consume_one_craft(&mut self, recipes: &RecipeRegistry) {
        let len = self.slot_count();
        for idx in 0..len {
            if let Some(stack) = self.slots[idx] {
                self.slots[idx] = SlotStack::new(stack.kind, stack.count - 1);
            }
        }
        self.recompute_output(recipes);
    }
}

/// Pure read-only preview of a drag-distribute operation mirroring `CraftingGrid::apply_drag_distribute`.
/// Returns `(projected_cursor_remaining, projected_slot_stacks)` for live client UI feedback.
pub fn preview_drag_distribute(
    drag_mode: DragDistributeMode,
    cursor: SlotStack,
    targets: &[ContainerSlot],
    inventory: &PlayerInventory,
    crafting: &CraftingSnapshot,
    max_stack: u8,
) -> (u8, Vec<(ContainerSlot, SlotStack)>) {
    let (w, h) = crafting.mode.dims();
    let craft_len = w * h;
    let mut valid: Vec<ContainerSlot> =
        Vec::with_capacity(targets.len().min(INVENTORY_SLOTS + MAX_CRAFTING_SLOTS));

    for &target in targets {
        if valid.contains(&target) {
            continue;
        }
        let current = match target {
            ContainerSlot::Inventory(idx) if (idx as usize) < INVENTORY_SLOTS => {
                inventory.slot(idx as usize)
            }
            ContainerSlot::CraftingInput(idx) if (idx as usize) < craft_len => {
                crafting.slot(idx as usize)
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
            ContainerSlot::CraftingInput(idx) => crafting.slot(idx as usize).map_or(0, |s| s.count),
            ContainerSlot::Container(_) => continue,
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

/// Collapses multiple writes to the same inventory slot into one delta per slot using final state.
pub fn dedup_slot_deltas(inventory: &PlayerInventory, deltas: Vec<SlotDelta>) -> Vec<SlotDelta> {
    let mut seen = [false; INVENTORY_SLOTS];
    let mut out = Vec::new();
    for d in deltas {
        let idx = d.slot as usize;
        if idx < INVENTORY_SLOTS && !seen[idx] {
            seen[idx] = true;
            out.push(SlotDelta {
                slot: d.slot,
                stack: inventory.slot(idx),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BLOCK_BIRCH_PLANKS, BLOCK_CRAFTING_TABLE, BLOCK_DIRT, BLOCK_GLASS, BLOCK_OAK_LOG,
        BLOCK_OAK_PLANKS, BLOCK_SAND, BLOCK_STONE,
    };

    fn test_recipes() -> RecipeRegistry {
        let planks_tag = Ingredient::AnyOf(vec![
            ItemKind::Block(BLOCK_OAK_PLANKS),
            ItemKind::Block(BLOCK_BIRCH_PLANKS),
        ]);
        RecipeRegistry::from_recipes(vec![
            // Positionless shapeless: 1 oak_log -> 4 oak_planks
            Recipe {
                id: "oak_planks".into(),
                pattern: RecipePattern::Shapeless(vec![Ingredient::Exact(ItemKind::Block(
                    BLOCK_OAK_LOG,
                ))]),
                output: SlotStack {
                    kind: ItemKind::Block(BLOCK_OAK_PLANKS),
                    count: 4,
                },
            },
            // Multi-ingredient shapeless with overlapping tag + exact item
            Recipe {
                id: "mixed_tag".into(),
                pattern: RecipePattern::Shapeless(vec![
                    planks_tag.clone(),
                    Ingredient::Exact(ItemKind::Block(BLOCK_OAK_PLANKS)),
                ]),
                output: SlotStack {
                    kind: ItemKind::Block(BLOCK_GLASS),
                    count: 1,
                },
            },
            // Shaped 2x2 using tag -> crafting_table
            Recipe {
                id: "crafting_table".into(),
                pattern: RecipePattern::Shaped(ShapedPattern {
                    width: 2,
                    height: 2,
                    cells: vec![
                        Some(planks_tag.clone()),
                        Some(planks_tag.clone()),
                        Some(planks_tag.clone()),
                        Some(planks_tag),
                    ],
                    mirror: true,
                }),
                output: SlotStack {
                    kind: ItemKind::Block(BLOCK_CRAFTING_TABLE),
                    count: 1,
                },
            },
            // Asymmetric 2x2 shaped (mirrored)
            Recipe {
                id: "asym_mirror".into(),
                pattern: RecipePattern::Shaped(ShapedPattern {
                    width: 2,
                    height: 2,
                    cells: vec![
                        Some(Ingredient::Exact(ItemKind::Block(BLOCK_STONE))),
                        Some(Ingredient::Exact(ItemKind::Block(BLOCK_SAND))),
                        None,
                        Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                    ],
                    mirror: true,
                }),
                output: SlotStack {
                    kind: ItemKind::Block(BLOCK_SAND),
                    count: 2,
                },
            },
            // 3x1 shaped (requires 3x3 table)
            Recipe {
                id: "three_wide".into(),
                pattern: RecipePattern::Shaped(ShapedPattern {
                    width: 3,
                    height: 1,
                    cells: vec![
                        Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                        Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                        Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                    ],
                    mirror: true,
                }),
                output: SlotStack {
                    kind: ItemKind::Block(BLOCK_STONE),
                    count: 3,
                },
            },
        ])
    }

    #[test]
    fn shapeless_matches_any_position_and_overlapping_tags() {
        let recipes = test_recipes();
        // Single oak log in bottom-right of 3x3
        let mut slots = [None; 9];
        slots[8] = Some(SlotStack {
            kind: ItemKind::Block(BLOCK_OAK_LOG),
            count: 2,
        });
        let matched = recipes.match_grid(3, 3, &slots).expect("should match");
        assert_eq!(matched.id, "oak_planks");
        assert_eq!(matched.output.count, 4);

        // Overlapping tag + exact: oak_planks placed before birch_planks
        let mut tag_slots = [None; 4];
        tag_slots[0] = Some(SlotStack {
            kind: ItemKind::Block(BLOCK_OAK_PLANKS),
            count: 1,
        });
        tag_slots[3] = Some(SlotStack {
            kind: ItemKind::Block(BLOCK_BIRCH_PLANKS),
            count: 1,
        });
        let matched = recipes.match_grid(2, 2, &tag_slots).expect("should match");
        assert_eq!(matched.id, "mixed_tag");
    }

    #[test]
    fn shaped_translates_across_3x3_and_mirrors_horizontally() {
        let recipes = test_recipes();
        // 2x2 crafting table placed in bottom-right corner of 3x3
        let mut slots = [None; 9];
        for idx in [4, 5, 7, 8] {
            slots[idx] = Some(SlotStack {
                kind: ItemKind::Block(BLOCK_BIRCH_PLANKS),
                count: 1,
            });
        }
        assert_eq!(
            recipes.match_grid(3, 3, &slots).map(|r| r.id.as_str()),
            Some("crafting_table")
        );

        // Mirrored asymmetric pattern in 2x2: [SAND, STONE / DIRT, None]
        let mirrored = [
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_SAND),
                count: 1,
            }),
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_STONE),
                count: 1,
            }),
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_DIRT),
                count: 1,
            }),
            None,
        ];
        assert_eq!(
            recipes.match_grid(2, 2, &mirrored).map(|r| r.id.as_str()),
            Some("asym_mirror")
        );

        // 3-wide recipe only matches in 3x3
        let mut row3 = [None; 9];
        row3[6] = Some(SlotStack {
            kind: ItemKind::Block(BLOCK_DIRT),
            count: 1,
        });
        row3[7] = row3[6];
        row3[8] = row3[6];
        assert_eq!(
            recipes.match_grid(3, 3, &row3).map(|r| r.id.as_str()),
            Some("three_wide")
        );
    }

    #[test]
    fn shift_craft_respects_inventory_capacity_and_never_dupes() {
        let recipes = test_recipes();
        let items = ItemRegistry::empty();
        let mut inv = PlayerInventory::new();
        // Fill all 36 slots except slot 0 (which has room for only 6 oak_planks).
        for i in 1..INVENTORY_SLOTS {
            inv.set_slot(
                i,
                Some(SlotStack {
                    kind: ItemKind::Block(BLOCK_STONE),
                    count: 64,
                }),
            );
        }
        inv.set_slot(
            0,
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_OAK_PLANKS),
                count: 58,
            }),
        );

        let mut grid = CraftingGrid::new_2x2();
        grid.slots[0] = Some(SlotStack {
            kind: ItemKind::Block(BLOCK_OAK_LOG),
            count: 5,
        });
        grid.recompute_output(&recipes);
        assert_eq!(grid.output().map(|s| s.count), Some(4));

        // Only 1 craft (4 planks -> 62) can fit; 2nd craft needs 4 more (66 > 64) so must stop.
        let res = grid.click_output_slot(
            SlotClickAction::ShiftLeft,
            &mut inv,
            GameMode::Survival,
            &items,
            &recipes,
        );
        assert!(res.crafting_changed && res.inventory_changed);
        assert_eq!(inv.slot(0).map(|s| s.count), Some(62));
        assert_eq!(grid.slot(0).map(|s| s.count), Some(4));
    }

    #[test]
    fn drag_distribute_even_split_across_2x2_crafts_table() {
        let recipes = test_recipes();
        let items = ItemRegistry::empty();
        let mut inv = PlayerInventory::new();
        let mut grid = CraftingGrid::new_2x2();

        // 10 planks split across all 4 slots -> 2 per slot, 2 left on cursor, crafting_table output.
        inv.set_cursor(Some(SlotStack {
            kind: ItemKind::Block(BLOCK_OAK_PLANKS),
            count: 10,
        }));
        let targets = [
            ContainerSlot::CraftingInput(0),
            ContainerSlot::CraftingInput(1),
            ContainerSlot::CraftingInput(2),
            ContainerSlot::CraftingInput(3),
            // Duplicate target must be ignored.
            ContainerSlot::CraftingInput(1),
        ];
        let res = grid.apply_drag_distribute(
            DragDistributeMode::EvenSplit,
            &targets,
            &mut inv,
            GameMode::Survival,
            &items,
            &recipes,
        );
        assert!(res.crafting_changed && res.inventory_changed);
        for i in 0..4 {
            assert_eq!(grid.slot(i).map(|s| s.count), Some(2));
        }
        assert_eq!(inv.cursor().map(|s| s.count), Some(2));
        assert_eq!(
            grid.output(),
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_CRAFTING_TABLE),
                count: 1,
            })
        );
    }

    #[test]
    fn drag_distribute_single_each_conserves_items_and_skips_ineligible() {
        let recipes = test_recipes();
        let items = ItemRegistry::empty();
        let mut inv = PlayerInventory::new();
        let mut grid = CraftingGrid::new_2x2();

        // Slot 0 has an incompatible block (stone); slot 1 is nearly full (63 planks).
        inv.set_slot(
            0,
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_STONE),
                count: 12,
            }),
        );
        inv.set_slot(
            1,
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_OAK_PLANKS),
                count: 63,
            }),
        );
        inv.set_cursor(Some(SlotStack {
            kind: ItemKind::Block(BLOCK_OAK_PLANKS),
            count: 4,
        }));

        let targets = [
            ContainerSlot::Inventory(0),
            ContainerSlot::Inventory(1),
            ContainerSlot::CraftingInput(0),
            ContainerSlot::CraftingInput(1),
        ];
        let res = grid.apply_drag_distribute(
            DragDistributeMode::SingleEach,
            &targets,
            &mut inv,
            GameMode::Survival,
            &items,
            &recipes,
        );
        assert!(res.crafting_changed && res.inventory_changed);
        // Stone slot untouched; slot 1 topped to 64; 2 crafting slots got 1 each; 1 left on cursor.
        assert_eq!(inv.slot(0).map(|s| s.kind), Some(ItemKind::Block(BLOCK_STONE)));
        assert_eq!(inv.slot(1).map(|s| s.count), Some(64));
        assert_eq!(grid.slot(0).map(|s| s.count), Some(1));
        assert_eq!(grid.slot(1).map(|s| s.count), Some(1));
        assert_eq!(inv.cursor().map(|s| s.count), Some(1));
    }

    #[test]
    fn assets_recipes_json_loads_and_matches_core_progression() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let blocks = BlockRegistry::load_from_file(root.join(crate::BLOCKS_JSON_PATH));
        let items = ItemRegistry::load_from_file(root.join(crate::ITEMS_JSON_PATH));
        let recipes =
            RecipeRegistry::load_from_file(root.join(RECIPES_JSON_PATH), &blocks, &items);

        let stick = ItemKind::Item(items.id_by_name("stick").unwrap());
        let iron_ingot = ItemKind::Item(items.id_by_name("iron_ingot").unwrap());
        let iron_pickaxe = ItemKind::Item(items.id_by_name("iron_pickaxe").unwrap());
        let iron_helmet = ItemKind::Item(items.id_by_name("iron_helmet").unwrap());
        let cobble = ItemKind::Block(blocks.id_by_name("cobblestone").unwrap());
        let furnace = ItemKind::Block(blocks.id_by_name("furnace").unwrap());
        let s = |kind| Some(SlotStack { kind, count: 1 });

        // 3x3 iron pickaxe
        let pick_grid = [
            s(iron_ingot), s(iron_ingot), s(iron_ingot),
            None,          s(stick),      None,
            None,          s(stick),      None,
        ];
        assert_eq!(
            recipes.match_grid(3, 3, &pick_grid).map(|r| r.output.kind),
            Some(iron_pickaxe)
        );

        // 3x2 iron helmet inside 3x3
        let helmet_grid = [
            s(iron_ingot), s(iron_ingot), s(iron_ingot),
            s(iron_ingot), None,          s(iron_ingot),
            None,          None,          None,
        ];
        assert_eq!(
            recipes.match_grid(3, 3, &helmet_grid).map(|r| r.output.kind),
            Some(iron_helmet)
        );

        // 3x3 cobblestone ring -> furnace
        let furnace_grid = [
            s(cobble), s(cobble), s(cobble),
            s(cobble), None,      s(cobble),
            s(cobble), s(cobble), s(cobble),
        ];
        assert_eq!(
            recipes.match_grid(3, 3, &furnace_grid).map(|r| r.output.kind),
            Some(furnace)
        );
    }
}
