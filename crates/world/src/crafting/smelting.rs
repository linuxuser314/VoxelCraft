use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::{BLOCK_AIR, BlockRegistry, FURNACE_SMELT_TICKS, ItemKind, ItemRegistry, SlotStack};

pub const SMELTING_JSON_PATH: &str = "assets/smelting.json";

fn default_smelt_count() -> u8 {
    1
}

fn default_cook_ticks() -> u16 {
    FURNACE_SMELT_TICKS
}

fn default_smelt_xp() -> u16 {
    1
}

#[derive(Debug, Deserialize)]
struct RawSmeltingFile {
    #[serde(default)]
    tags: HashMap<String, Vec<String>>,
    #[serde(default)]
    recipes: Vec<RawSmeltRecipeDef>,
    #[serde(default)]
    fuels: Vec<RawFuelDef>,
}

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

#[derive(Debug, Deserialize)]
struct RawFuelDef {
    item: String,
    burn_ticks: u16,
    #[serde(default)]
    remainder: Option<String>,
}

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

/// Single smelting conversion rule resolved to concrete `ItemKind` IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmeltRecipe {
    pub output: SlotStack,
    pub cook_ticks: u16,
    pub xp: u16,
}

/// Data-driven smelting & fuel lookup table loaded from `assets/smelting.json`.
#[derive(Clone, Debug, Default)]
pub struct SmeltingTable {
    recipes: FxHashMap<ItemKind, SmeltRecipe>,
    fuels: FxHashMap<ItemKind, u16>,
    fuel_remainders: FxHashMap<ItemKind, ItemKind>,
    // KEEP: Cached registry lookups for workstation smart-routing (EnchantingTable / BrewingStand).
    lapis_lazuli: Option<ItemKind>,
    blaze_powder: Option<ItemKind>,
}

impl SmeltingTable {
    pub fn empty() -> Self {
        Self::default()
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
        }
    }

    /// Loads smelting recipes and fuel burn durations from `assets/smelting.json`.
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
                    damage: 0,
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
