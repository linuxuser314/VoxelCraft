use rustc_hash::FxHashMap;
#[cfg(not(target_arch = "wasm32"))]
use serde::Deserialize;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use crate::{
    BLOCK_AIR, ITEM_ROM, ItemKind, RomId, SLUG_INDEX, SMELTING_ROM, SlotStack, lookup_slug,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::{BlockRegistry, FURNACE_SMELT_TICKS, ItemRegistry};

pub const SMELTING_JSON_PATH: &str = "assets/smelting.json";

#[cfg(not(target_arch = "wasm32"))]
fn default_smelt_count() -> u8 {
    1
}

#[cfg(not(target_arch = "wasm32"))]
fn default_cook_ticks() -> u16 {
    FURNACE_SMELT_TICKS
}

#[cfg(not(target_arch = "wasm32"))]
fn default_smelt_xp() -> u16 {
    1
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct RawSmeltingFile {
    #[serde(default)]
    tags: HashMap<String, Vec<String>>,
    #[serde(default)]
    recipes: Vec<RawSmeltRecipeDef>,
    #[serde(default)]
    fuels: Vec<RawFuelDef>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct RawSmeltRecipeDef {
    input: String,
    output: String,
    #[serde(default = "default_smelt_count")]
    count: u8,
    #[serde(default = "default_cook_ticks")]
    cook_ticks: u16,
    #[serde(default = "default_smelt_xp")]
    xp: u16,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct RawFuelDef {
    item: String,
    burn_ticks: u16,
    #[serde(default)]
    remainder: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_smelt_item_kind(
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

#[cfg(not(target_arch = "wasm32"))]
fn expand_smelt_spec(
    spec: &str,
    tags: &HashMap<String, Vec<ItemKind>>,
    blocks: &BlockRegistry,
    items: &ItemRegistry,
) -> Option<Vec<ItemKind>> {
    if let Some(tag_name) = spec.strip_prefix('#') {
        tags.get(tag_name).cloned()
    } else {
        parse_smelt_item_kind(spec, blocks, items).map(|kind| vec![kind])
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
    /// Constructs a zero-`fs`, zero-allocation smelting registry backed by `SMELTING_ROM`.
    pub fn new() -> Self {
        // WIP: `SMELTING_ROM` currently encodes recipes only; fuel burn times and remainders
        // remain in `assets/smelting.json` via `load_from_file` until added to ROM codegen.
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

    /// Loads smelting recipes and fuel burn durations from `assets/smelting.json` (optional native override).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_file<P: AsRef<Path>>(
        path: P,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> Self {
        let path = path.as_ref();
        let raw = fs::read_to_string(path).unwrap_or_else(|e| {
            panic!(
                "Required smelting registry file '{}' could not be read: {e}",
                path.display()
            )
        });
        let parsed: RawSmeltingFile = serde_json::from_str(&raw).unwrap_or_else(|e| {
            panic!(
                "Failed to parse smelting registry JSON '{}': {e}",
                path.display()
            )
        });

        let mut resolved_tags: HashMap<String, Vec<ItemKind>> = HashMap::new();
        for (tag_name, entries) in &parsed.tags {
            assert!(
                !entries.is_empty(),
                "Smelting tag '#{tag_name}' in '{}' must not be empty",
                path.display()
            );
            let mut kinds = Vec::with_capacity(entries.len());
            for entry in entries {
                let kind = parse_smelt_item_kind(entry, blocks, items).unwrap_or_else(|| {
                    panic!(
                        "Unknown block/item '{entry}' in smelting tag '#{tag_name}' in '{}'",
                        path.display()
                    )
                });
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            resolved_tags.insert(tag_name.clone(), kinds);
        }

        let mut table = Self {
            recipes: FxHashMap::default(),
            fuels: FxHashMap::default(),
            fuel_remainders: FxHashMap::default(),
            lapis_lazuli: items.id_by_name("lapis_lazuli").map(ItemKind::Item),
            blaze_powder: items.id_by_name("blaze_powder").map(ItemKind::Item),
            is_rom: false,
        };

        for raw_recipe in &parsed.recipes {
            let output_kind = parse_smelt_item_kind(&raw_recipe.output, blocks, items)
                .unwrap_or_else(|| {
                    panic!(
                        "Unknown smelting output '{}' in '{}'",
                        raw_recipe.output,
                        path.display()
                    )
                });
            let max_stack = output_kind.max_stack(items);
            assert!(
                raw_recipe.count >= 1 && raw_recipe.count <= max_stack,
                "Invalid smelting output count {} (max {max_stack}) for '{}' in '{}'",
                raw_recipe.count,
                raw_recipe.output,
                path.display()
            );
            assert!(
                raw_recipe.cook_ticks >= 1,
                "Smelting recipe '{}' -> '{}' in '{}' must have cook_ticks >= 1",
                raw_recipe.input,
                raw_recipe.output,
                path.display()
            );

            let recipe = SmeltRecipe {
                output: SlotStack {
                    kind: output_kind,
                    count: raw_recipe.count,
                    flags: 0,
                    extra: None,
                },
                cook_ticks: raw_recipe.cook_ticks,
                xp: raw_recipe.xp,
            };

            let inputs = expand_smelt_spec(&raw_recipe.input, &resolved_tags, blocks, items)
                .unwrap_or_else(|| {
                    panic!(
                        "Unknown smelting input '{}' in '{}'",
                        raw_recipe.input,
                        path.display()
                    )
                });
            for input in inputs {
                // WHY: Reject duplicate inputs eagerly so conflicting JSON entries never silently shadow each other.
                let prev = table.recipes.insert(input, recipe);
                assert!(
                    prev.is_none(),
                    "Duplicate smelting input '{}' ({:?}) in '{}'",
                    raw_recipe.input,
                    input,
                    path.display()
                );
            }
        }

        for raw_fuel in &parsed.fuels {
            assert!(
                raw_fuel.burn_ticks >= 1,
                "Fuel '{}' in '{}' must have burn_ticks >= 1",
                raw_fuel.item,
                path.display()
            );
            let remainder = raw_fuel.remainder.as_deref().map(|spec| {
                parse_smelt_item_kind(spec, blocks, items).unwrap_or_else(|| {
                    panic!(
                        "Unknown fuel remainder '{spec}' for '{}' in '{}'",
                        raw_fuel.item,
                        path.display()
                    )
                })
            });

            let fuel_kinds = expand_smelt_spec(&raw_fuel.item, &resolved_tags, blocks, items)
                .unwrap_or_else(|| {
                    panic!(
                        "Unknown fuel item '{}' in '{}'",
                        raw_fuel.item,
                        path.display()
                    )
                });
            for kind in fuel_kinds {
                let prev = table.fuels.insert(kind, raw_fuel.burn_ticks);
                assert!(
                    prev.is_none(),
                    "Duplicate fuel entry '{}' ({:?}) in '{}'",
                    raw_fuel.item,
                    kind,
                    path.display()
                );
                if let Some(rem) = remainder {
                    table.fuel_remainders.insert(kind, rem);
                }
            }
        }

        table
    }

    #[inline]
    pub fn recipe(&self, input: ItemKind) -> Option<SmeltRecipe> {
        if self.is_rom {
            return SMELTING_ROM
                .iter()
                .find_map(|&(rom_in, rom_out, cook_ticks, xp)| {
                    let in_kind = rom_id_to_item_kind(rom_in)?;
                    if in_kind != input {
                        return None;
                    }
                    let out_kind = rom_id_to_item_kind(rom_out)?;
                    Some(SmeltRecipe {
                        output: SlotStack {
                            kind: out_kind,
                            count: 1,
                            flags: 0,
                            extra: None,
                        },
                        cook_ticks,
                        // WHY: `SMELTING_ROM` stores fractional vanilla XP (`f32`), while
                        // `SmeltRecipe::xp` is integer `u16`; ceiling preserves non-zero XP awards.
                        xp: xp.max(0.0).ceil() as u16,
                    })
                });
        }
        self.recipes.get(&input).copied()
    }

    #[inline]
    pub fn fuel_ticks(&self, fuel: ItemKind) -> u16 {
        self.fuels.get(&fuel).copied().unwrap_or(0)
    }

    #[inline]
    pub fn is_fuel(&self, fuel: ItemKind) -> bool {
        self.fuel_ticks(fuel) > 0
    }

    /// Returns the leftover container item when a fuel is consumed (e.g. `lava_bucket` -> `bucket`).
    #[inline]
    pub fn fuel_remainder(&self, fuel: ItemKind) -> Option<ItemKind> {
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
