use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::fs;
use std::path::Path;

pub const ITEMS_JSON_PATH: &str = "assets/items.json";
pub const DEFAULT_ITEM_MAX_STACK: u16 = 64;

fn default_max_stack() -> u16 {
    DEFAULT_ITEM_MAX_STACK
}

fn default_mining_speed() -> f32 {
    1.0
}

/// Tool classification shared between `blocks.json` (`preferred_tool`) and `items.json` (`tool_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    Sword,
    Shears,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ItemDef {
    pub id: u16,
    pub name: String,
    /// Filename relative to `assets/textures/items/` (loaded into an item Texture2DArray in Part 2).
    pub texture: String,
    #[serde(default = "default_max_stack")]
    pub max_stack: u16,
    /// Optional tool category used for preferred-tool speedups and harvest tier checks.
    #[serde(default)]
    pub tool_type: Option<ToolKind>,
    /// Harvest tier (`0` = hand, `1` = wood/gold, `2` = stone/copper, `3` = iron, `4` = diamond).
    #[serde(default)]
    pub harvest_tier: u8,
    /// Mining speed multiplier when breaking blocks matching `tool_type` (defaults to `1.0`).
    #[serde(default = "default_mining_speed")]
    pub mining_speed: f32,
    /// Maximum durability uses (`0` = non-durable / indestructible item).
    #[serde(default)]
    pub max_durability: u16,
}

#[derive(Debug, Deserialize)]
struct ItemsFile {
    items: Vec<ItemDef>,
}

/// Immutable runtime registry of non-block items loaded from `assets/items.json`.
// KEEP: `texture_files` and `tile()` are consumed by the Part 2 GPU item Texture2DArray pipeline.
pub struct ItemRegistry {
    pub definitions: Vec<ItemDef>,
    pub texture_files: Vec<String>,
    by_id: FxHashMap<u16, usize>,
    by_name: FxHashMap<String, u16>,
    tiles: FxHashMap<u16, u32>,
}

impl Default for ItemRegistry {
    fn default() -> Self {
        Self::empty()
    }
}

impl ItemRegistry {
    pub fn empty() -> Self {
        Self {
            definitions: Vec::new(),
            texture_files: Vec::new(),
            by_id: FxHashMap::default(),
            by_name: FxHashMap::default(),
            tiles: FxHashMap::default(),
        }
    }

    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Self {
        let path = path.as_ref();
        let raw = fs::read_to_string(path).unwrap_or_else(|e| {
            panic!(
                "Required item registry file '{}' could not be read: {e}",
                path.display()
            )
        });
        let parsed: ItemsFile = serde_json::from_str(&raw).unwrap_or_else(|e| {
            panic!(
                "Failed to parse item registry JSON '{}': {e}",
                path.display()
            )
        });

        let mut by_id = FxHashMap::default();
        let mut by_name = FxHashMap::default();
        let mut texture_files = Vec::new();
        let mut tex_to_layer: FxHashMap<String, u32> = FxHashMap::default();
        let mut tiles = FxHashMap::default();

        for (idx, def) in parsed.items.iter().enumerate() {
            assert!(
                def.id != 0,
                "Item '{}' cannot use id 0 (reserved)",
                def.name
            );
            assert!(
                by_id.insert(def.id, idx).is_none(),
                "Duplicate item id {} in '{}'",
                def.id,
                path.display()
            );
            assert!(
                by_name.insert(def.name.clone(), def.id).is_none(),
                "Duplicate item name '{}' in '{}'",
                def.name,
                path.display()
            );

            let layer = if let Some(&existing) = tex_to_layer.get(&def.texture) {
                existing
            } else {
                let next = texture_files.len() as u32;
                texture_files.push(def.texture.clone());
                tex_to_layer.insert(def.texture.clone(), next);
                next
            };
            tiles.insert(def.id, layer);
        }

        Self {
            definitions: parsed.items,
            texture_files,
            by_id,
            by_name,
            tiles,
        }
    }

    #[inline]
    pub fn get(&self, id: u16) -> Option<&ItemDef> {
        let &idx = self.by_id.get(&id)?;
        self.definitions.get(idx)
    }

    #[inline]
    pub fn id_by_name(&self, name: &str) -> Option<u16> {
        self.by_name.get(name).copied()
    }

    #[inline]
    pub fn max_stack(&self, id: u16) -> u16 {
        self.get(id)
            .map(|d| d.max_stack.max(1))
            .unwrap_or(DEFAULT_ITEM_MAX_STACK)
    }

    /// Returns maximum durability uses for `id`, or `0` if unknown or non-durable.
    #[inline]
    pub fn max_durability(&self, id: u16) -> u16 {
        self.get(id).map(|d| d.max_durability).unwrap_or(0)
    }

    // KEEP: Used by Part 2 2D item instanced renderer to look up Texture2DArray layer.
    #[inline]
    pub fn tile(&self, id: u16) -> Option<u32> {
        self.tiles.get(&id).copied()
    }
}
