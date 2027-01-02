use crate::{BLOCK_ROM, ITEM_ROM, ItemKind, ItemRegistry, SLUG_INDEX, ToolKind, lookup_slug};
use rustc_hash::FxHashMap;
use serde::Deserialize;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

pub const BLOCKS_JSON_PATH: &str = "assets/blocks.json";
/// Sentinel `mine_ticks` value for unbreakable blocks in Survival (e.g. bedrock).
pub const MINE_TICKS_UNBREAKABLE: u16 = u16::MAX;

pub const BLOCK_AIR: u8 = 0;
pub const BLOCK_STONE: u8 = 1;
pub const BLOCK_GRASS: u8 = 2;
pub const BLOCK_GRASS_DIRT: u8 = BLOCK_GRASS;
pub const BLOCK_WOOD: u8 = 3;
pub const BLOCK_BRICK: u8 = 4;
pub const BLOCK_DIRT: u8 = 5;
pub const BLOCK_OAK_LOG: u8 = 6;
pub const BLOCK_OAK_LEAVES: u8 = 7;
pub const BLOCK_LEAVES: u8 = BLOCK_OAK_LEAVES;
pub const BLOCK_GLASS: u8 = 8;
pub const BLOCK_WATER: u8 = 9;
pub const BLOCK_SAND: u8 = 10;
pub const BLOCK_GRAVEL: u8 = 11;
pub const BLOCK_DEEPSLATE: u8 = 12;
pub const BLOCK_BEDROCK: u8 = 13;
pub const BLOCK_COAL_ORE: u8 = 14;
pub const BLOCK_IRON_ORE: u8 = 15;
pub const BLOCK_GOLD_ORE: u8 = 16;
pub const BLOCK_DIAMOND_ORE: u8 = 17;
pub const BLOCK_REDSTONE_ORE: u8 = 18;
pub const BLOCK_LAPIS_ORE: u8 = 19;
pub const BLOCK_EMERALD_ORE: u8 = 20;
pub const BLOCK_COPPER_ORE: u8 = 21;
pub const BLOCK_DEEPSLATE_COAL_ORE: u8 = 22;
pub const BLOCK_DEEPSLATE_IRON_ORE: u8 = 23;
pub const BLOCK_DEEPSLATE_GOLD_ORE: u8 = 24;
pub const BLOCK_DEEPSLATE_DIAMOND_ORE: u8 = 25;
pub const BLOCK_DEEPSLATE_REDSTONE_ORE: u8 = 26;
pub const BLOCK_DEEPSLATE_LAPIS_ORE: u8 = 27;
pub const BLOCK_DEEPSLATE_EMERALD_ORE: u8 = 28;
pub const BLOCK_DEEPSLATE_COPPER_ORE: u8 = 29;
pub const BLOCK_OAK_PLANKS: u8 = 30;
pub const BLOCK_BIRCH_LOG: u8 = 31;
pub const BLOCK_BIRCH_LEAVES: u8 = 32;
pub const BLOCK_BIRCH_PLANKS: u8 = 33;
pub const BLOCK_SPRUCE_LOG: u8 = 34;
pub const BLOCK_SPRUCE_LEAVES: u8 = 35;
pub const BLOCK_SPRUCE_PLANKS: u8 = 36;
pub const BLOCK_CRAFTING_TABLE: u8 = 37;
pub const BLOCK_SUGARCANE: u8 = 38;
pub const BLOCK_FARMLAND_DRY: u8 = 39;
pub const BLOCK_FARMLAND_WET: u8 = 40;
pub const BLOCK_OBSIDIAN: u8 = 41;
pub const BLOCK_COBBLESTONE: u8 = 42;
pub const BLOCK_SMOOTH_STONE: u8 = 43;
pub const BLOCK_BOOKSHELF: u8 = 44;
pub const BLOCK_HAY_BLOCK: u8 = 45;
pub const BLOCK_CHEST: u8 = 46;
pub const BLOCK_FURNACE: u8 = 47;
pub const BLOCK_ENCHANTING_TABLE: u8 = 48;
pub const BLOCK_ANVIL: u8 = 49;
pub const BLOCK_BREWING_STAND: u8 = 50;
pub const BLOCK_BLAST_FURNACE: u8 = 51;
pub const BLOCK_SMOKER: u8 = 52;
pub const BLOCK_CARTOGRAPHY_TABLE: u8 = 53;
pub const BLOCK_FLETCHING_TABLE: u8 = 54;
pub const BLOCK_GRINDSTONE: u8 = 55;
pub const BLOCK_LECTERN: u8 = 56;
pub const BLOCK_LOOM: u8 = 57;
pub const BLOCK_SMITHING_TABLE: u8 = 58;
pub const BLOCK_STONECUTTER: u8 = 59;
pub const BLOCK_BARREL: u8 = 60;
pub const BLOCK_COMPOSTER: u8 = 61;
pub const BLOCK_CAULDRON: u8 = 62;
pub const BLOCK_COAL_BLOCK: u8 = 63;
pub const BLOCK_IRON_BLOCK: u8 = 64;
pub const BLOCK_RAW_IRON_BLOCK: u8 = 65;
pub const BLOCK_GOLD_BLOCK: u8 = 66;
pub const BLOCK_RAW_GOLD_BLOCK: u8 = 67;
pub const BLOCK_COPPER_BLOCK: u8 = 68;
pub const BLOCK_RAW_COPPER_BLOCK: u8 = 69;
pub const BLOCK_DIAMOND_BLOCK: u8 = 70;
pub const BLOCK_EMERALD_BLOCK: u8 = 71;
pub const BLOCK_LAPIS_BLOCK: u8 = 72;
pub const BLOCK_REDSTONE_BLOCK: u8 = 73;
pub const BLOCK_STRIPPED_OAK_LOG: u8 = 74;
pub const BLOCK_STRIPPED_BIRCH_LOG: u8 = 75;
pub const BLOCK_STRIPPED_SPRUCE_LOG: u8 = 76;
pub const BLOCK_OAK_SAPLING: u8 = 77;
pub const BLOCK_BIRCH_SAPLING: u8 = 78;
pub const BLOCK_SPRUCE_SAPLING: u8 = 79;
pub const BLOCK_WHEAT_CROP: u8 = 80;
pub const BLOCK_CARROT_CROP: u8 = 81;
pub const BLOCK_POTATO_CROP: u8 = 82;

/// Cardinal directions matching mesher face indices and shader shading:
/// `0: +X`, `1: -X`, `2: +Y (top)`, `3: -Y (bottom)`, `4: +Z`, `5: -Z`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    PosX = 0,
    NegX = 1,
    PosY = 2,
    NegY = 3,
    PosZ = 4,
    NegZ = 5,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::PosX,
        Face::NegX,
        Face::PosY,
        Face::NegY,
        Face::PosZ,
        Face::NegZ,
    ];

    #[inline(always)]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline(always)]
    pub const fn offset(self) -> (i32, i32, i32) {
        match self {
            Face::PosX => (1, 0, 0),
            Face::NegX => (-1, 0, 0),
            Face::PosY => (0, 1, 0),
            Face::NegY => (0, -1, 0),
            Face::PosZ => (0, 0, 1),
            Face::NegZ => (0, 0, -1),
        }
    }
}

/// Per-face texture array layer indices in a block's local space:
/// `[PosX (right), NegX (left), PosY (top), NegY (bottom), PosZ (front), NegZ (back)]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockFaceTiles {
    pub faces: [u32; 6],
}

impl BlockFaceTiles {
    pub const fn all(tile: u32) -> Self {
        Self { faces: [tile; 6] }
    }

    pub const fn top_bottom_sides(top: u32, bottom: u32, side: u32) -> Self {
        Self {
            faces: [side, side, top, bottom, side, side],
        }
    }

    pub const fn unique(
        right: u32,
        left: u32,
        top: u32,
        bottom: u32,
        front: u32,
        back: u32,
    ) -> Self {
        Self {
            faces: [right, left, top, bottom, front, back],
        }
    }
}

/// Maps a world-space face into a block's local face space for any 6-way `facing`
/// orientation (`facing == Face::PosZ` is the identity / default orientation).
/// Enables blocks like observers, furnaces, and pistons with unique faces per side.
#[inline]
pub const fn world_face_to_local(world_face: Face, facing: Face) -> Face {
    match facing {
        Face::PosZ => world_face,
        Face::NegZ => match world_face {
            Face::PosX => Face::NegX,
            Face::NegX => Face::PosX,
            Face::PosY => Face::PosY,
            Face::NegY => Face::NegY,
            Face::PosZ => Face::NegZ,
            Face::NegZ => Face::PosZ,
        },
        Face::PosX => match world_face {
            Face::PosX => Face::PosZ,
            Face::NegX => Face::NegZ,
            Face::PosY => Face::PosY,
            Face::NegY => Face::NegY,
            Face::PosZ => Face::NegX,
            Face::NegZ => Face::PosX,
        },
        Face::NegX => match world_face {
            Face::PosX => Face::NegZ,
            Face::NegX => Face::PosZ,
            Face::PosY => Face::PosY,
            Face::NegY => Face::NegY,
            Face::PosZ => Face::PosX,
            Face::NegZ => Face::NegX,
        },
        Face::PosY => match world_face {
            Face::PosX => Face::PosX,
            Face::NegX => Face::NegX,
            Face::PosY => Face::PosZ,
            Face::NegY => Face::NegZ,
            Face::PosZ => Face::NegY,
            Face::NegZ => Face::PosY,
        },
        Face::NegY => match world_face {
            Face::PosX => Face::PosX,
            Face::NegX => Face::NegX,
            Face::PosY => Face::NegZ,
            Face::NegY => Face::PosZ,
            Face::PosZ => Face::PosY,
            Face::NegZ => Face::NegY,
        },
    }
}

/// Transparency / render-pass classification configured per block in `blocks.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RenderMode {
    /// Fully solid block; culls adjacent faces behind it.
    #[default]
    Opaque,
    /// Alpha-tested cutout (e.g. leaves, glass); discards alpha < 0.5 and writes depth.
    Cutout,
    /// Alpha-blended translucent (e.g. water, tinted glass); drawn back-to-front without depth writes.
    Translucent,
}

/// Right-click interaction behavior configured per block in `blocks.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockInteraction {
    #[default]
    None,
    CraftingTable,
    // WIP: Container/workstation variants parsed from `blocks.json` and kept as inert
    // no-ops on the server until their dedicated UIs and mechanics are implemented.
    Chest,
    Furnace,
    EnchantingTable,
    Anvil,
    BrewingStand,
}

/// Flexible per-face texture specification parsed from `blocks.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum TextureSpec {
    /// All 6 local faces specified individually (e.g. observers, furnaces).
    Unique {
        right: String,
        left: String,
        top: String,
        bottom: String,
        front: String,
        back: String,
    },
    /// Top, bottom, and 4 side faces (e.g. grass, logs).
    TopBottomSide {
        top: String,
        bottom: String,
        side: String,
    },
    /// Single texture for all 6 faces: `{ "all": "stone.png" }`.
    All { all: String },
    /// Shorthand single texture string: `"stone.png"`.
    Single(String),
}

#[derive(Clone, Debug, Deserialize)]
pub struct BlockDef {
    pub id: u8,
    pub name: String,
    /// Legacy base mining duration in 1/20s ticks (`None`/`Some(0)` = instant, `u16::MAX` = unbreakable).
    // KEEP: Retained until Pass 3B migrates client/server mining loops onto `compute_break_ticks`.
    #[serde(default)]
    pub mine_ticks: Option<u16>,
    /// Vanilla-style block hardness (`0.0` = instant break, `< 0.0` = unbreakable, e.g. `-1.0`).
    #[serde(default)]
    pub hardness: f32,
    /// Optional preferred tool class for mining speedups and harvest tier checks.
    #[serde(default)]
    pub preferred_tool: Option<ToolKind>,
    /// Minimum harvest tier required to yield drops (`0` = hand, `1` = wood/gold,
    /// `2` = stone/copper, `3` = iron, `4` = diamond).
    #[serde(default)]
    pub min_tier: u8,
    #[serde(default)]
    pub render: RenderMode,
    /// Whether shared faces between two adjacent blocks of the exact same ID are culled.
    /// Defaults to `true` for opaque/translucent blocks and `false` for cutout blocks.
    #[serde(default)]
    pub cull_same: Option<bool>,
    /// Optional data-driven drop override: `"none"`, `"block:<name>"`, or `"item:<name>"`.
    /// When omitted, breaking the block in Survival drops 1x itself (`DropKind::Block(id)`).
    #[serde(default)]
    pub drop: Option<String>,
    /// Optional drop stack count (defaults to 1 when a drop is produced).
    #[serde(default)]
    pub drop_count: Option<u16>,
    /// Optional XP orb value spawned when mined in Survival.
    #[serde(default)]
    pub drop_xp: Option<u16>,
    /// Optional right-click interaction action (e.g. `"crafting_table"`).
    #[serde(default)]
    pub interact: BlockInteraction,
    pub textures: TextureSpec,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct BlocksFile {
    blocks: Vec<BlockDef>,
}

/// Compact runtime entry stored in a flat 256-slot table for O(1) meshing & gameplay lookups.
#[derive(Clone, Copy, Debug)]
pub struct ResolvedBlock {
    pub defined: bool,
    pub mine_ticks: Option<u16>,
    pub hardness: f32,
    pub preferred_tool: Option<ToolKind>,
    pub min_tier: u8,
    pub render: RenderMode,
    pub cull_same: bool,
    pub interact: BlockInteraction,
    pub tiles: BlockFaceTiles,
}

impl ResolvedBlock {
    const UNDEFINED: Self = Self {
        defined: false,
        mine_ticks: None,
        hardness: 0.0,
        preferred_tool: None,
        min_tier: 0,
        render: RenderMode::Opaque,
        cull_same: true,
        interact: BlockInteraction::None,
        tiles: BlockFaceTiles::all(0),
    };

    #[inline]
    pub fn is_unbreakable(&self) -> bool {
        self.hardness < 0.0 || matches!(self.mine_ticks, Some(MINE_TICKS_UNBREAKABLE))
    }

    /// Returns mining duration in seconds (`Some(0.0)` = instant, `None` = unbreakable).
    // KEEP: Retained for Pass 3A compatibility until Pass 3B switches client interaction to `compute_break_ticks`.
    #[inline]
    pub fn mine_duration_secs(&self) -> Option<f32> {
        if self.is_unbreakable() {
            return None;
        }
        match self.mine_ticks {
            None | Some(0) => Some(0.0),
            Some(MINE_TICKS_UNBREAKABLE) => None,
            Some(ticks) => Some(ticks as f32 * 0.05),
        }
    }
}

/// Returns `true` if `held_item` satisfies `block`'s preferred tool and harvest tier gate
/// (granting Survival drops and the `1.5x` break-time multiplier instead of `5.0x`).
#[inline]
pub fn can_harvest_block(
    block: &ResolvedBlock,
    held_item: Option<ItemKind>,
    items: &ItemRegistry,
) -> bool {
    if !block.defined || block.is_unbreakable() {
        return false;
    }
    if block.min_tier == 0 {
        return true;
    }
    let Some(item_id) = held_item.and_then(ItemKind::item_id) else {
        return false;
    };
    let Some(item_def) = items.get(item_id) else {
        return false;
    };
    let tool_matches = match block.preferred_tool {
        Some(req_tool) => item_def.tool_type == Some(req_tool),
        None => true,
    };
    tool_matches && item_def.harvest_tier >= block.min_tier
}

/// Computes the Survival break duration in 20 TPS ticks for `block` mined with `held_item`.
/// Returns `None` for unbreakable/undefined blocks, `Some(0)` for instant-break blocks
/// (`hardness == 0.0`), and `Some(ceil(20.0 * hardness * mult / effective_speed))` otherwise.
#[inline]
pub fn compute_break_ticks(
    block: &ResolvedBlock,
    held_item: Option<ItemKind>,
    items: &ItemRegistry,
) -> Option<u32> {
    if !block.defined || block.is_unbreakable() {
        return None;
    }
    if block.hardness == 0.0 {
        return Some(0);
    }

    let multiplier = if can_harvest_block(block, held_item, items) {
        1.5_f32
    } else {
        5.0_f32
    };

    let effective_speed = match (block.preferred_tool, held_item.and_then(ItemKind::item_id)) {
        (Some(pref), Some(item_id)) => items
            .get(item_id)
            .filter(|def| def.tool_type == Some(pref))
            // WHY: Guard against non-positive JSON speeds so division never yields NaN/Inf.
            .map(|def| def.mining_speed.max(1.0))
            .unwrap_or(1.0),
        _ => 1.0,
    };

    let ticks = (20.0_f32 * block.hardness * multiplier / effective_speed).ceil() as u32;
    Some(ticks.max(1))
}

const fn build_rom_block_table() -> [ResolvedBlock; 256] {
    let mut table = [ResolvedBlock::UNDEFINED; 256];
    let mut idx = 1; // Skip index 0 (BLOCK_AIR).
    while idx < BLOCK_ROM.len() {
        let entry = &BLOCK_ROM[idx];
        let id = entry.id.0;
        if id != 0 && id <= u8::MAX as u16 {
            table[id as usize] = ResolvedBlock {
                defined: true,
                // WHY: `BLOCK_ROM` omits legacy `mine_ticks`; break times use `hardness` via `compute_break_ticks`.
                mine_ticks: None,
                hardness: entry.hardness,
                preferred_tool: entry.preferred_tool,
                min_tier: entry.min_tier,
                render: entry.render,
                cull_same: entry.cull_same,
                interact: entry.interact,
                tiles: BlockFaceTiles::unique(
                    entry.face_textures[0] as u32,
                    entry.face_textures[1] as u32,
                    entry.face_textures[2] as u32,
                    entry.face_textures[3] as u32,
                    entry.face_textures[4] as u32,
                    entry.face_textures[5] as u32,
                ),
            };
        }
        idx += 1;
    }
    table
}

const ROM_BLOCK_TABLE: [ResolvedBlock; 256] = build_rom_block_table();

/// Runtime block registry backed by `.rodata` (`BLOCK_ROM` / `SLUG_INDEX`) by default,
/// with optional `assets/blocks.json` override on non-wasm32 targets.
/// Immutable after startup so Rayon meshing workers can share `&BlockRegistry` lock-free.
pub struct BlockRegistry {
    table: [ResolvedBlock; 256],
    // KEEP: Populated only by `load_from_file` until legacy texture-asset callers are removed.
    pub texture_files: Vec<String>,
    pub definitions: Vec<BlockDef>,
    by_name: FxHashMap<String, u8>,
    is_rom: bool,
}

impl Default for BlockRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockRegistry {
    /// Constructs a zero-`fs`, zero-allocation registry directly from `.rodata` ROM tables.
    pub fn new() -> Self {
        Self {
            table: ROM_BLOCK_TABLE,
            texture_files: Vec::new(),
            definitions: Vec::new(),
            by_name: FxHashMap::default(),
            is_rom: true,
        }
    }

    /// Loads and validates block definitions from a JSON file (optional native override).
    /// Panics if the file is missing, unreadable, malformed, or contains conflicting IDs/names.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Self {
        let path = path.as_ref();
        let raw = fs::read_to_string(path).unwrap_or_else(|e| {
            panic!(
                "Required block registry file '{}' could not be read: {e}",
                path.display()
            )
        });
        let parsed: BlocksFile = serde_json::from_str(&raw).unwrap_or_else(|e| {
            panic!(
                "Failed to parse block registry JSON '{}': {e}",
                path.display()
            )
        });

        assert!(
            !parsed.blocks.is_empty(),
            "Block registry '{}' must define at least one block",
            path.display()
        );

        let mut table = [ResolvedBlock::UNDEFINED; 256];
        let mut texture_files = Vec::new();
        let mut tex_to_layer: FxHashMap<String, u32> = FxHashMap::default();
        let mut by_name: FxHashMap<String, u8> = FxHashMap::default();

        let mut intern_tex = |file: &str| -> u32 {
            if let Some(&layer) = tex_to_layer.get(file) {
                layer
            } else {
                let layer = texture_files.len() as u32;
                texture_files.push(file.to_owned());
                tex_to_layer.insert(file.to_owned(), layer);
                layer
            }
        };

        for def in &parsed.blocks {
            assert!(
                def.id != BLOCK_AIR,
                "Block '{}' cannot use id 0 (reserved for air)",
                def.name
            );
            assert!(
                !table[def.id as usize].defined,
                "Duplicate block id {} in '{}'",
                def.id,
                path.display()
            );
            assert!(
                by_name.insert(def.name.clone(), def.id).is_none(),
                "Duplicate block name '{}' in '{}'",
                def.name,
                path.display()
            );

            let tiles = match &def.textures {
                TextureSpec::Single(f) | TextureSpec::All { all: f } => {
                    BlockFaceTiles::all(intern_tex(f))
                }
                TextureSpec::TopBottomSide { top, bottom, side } => {
                    BlockFaceTiles::top_bottom_sides(
                        intern_tex(top),
                        intern_tex(bottom),
                        intern_tex(side),
                    )
                }
                TextureSpec::Unique {
                    right,
                    left,
                    top,
                    bottom,
                    front,
                    back,
                } => BlockFaceTiles::unique(
                    intern_tex(right),
                    intern_tex(left),
                    intern_tex(top),
                    intern_tex(bottom),
                    intern_tex(front),
                    intern_tex(back),
                ),
            };

            let cull_same = def
                .cull_same
                .unwrap_or(!matches!(def.render, RenderMode::Cutout));

            table[def.id as usize] = ResolvedBlock {
                defined: true,
                mine_ticks: def.mine_ticks,
                hardness: def.hardness,
                preferred_tool: def.preferred_tool,
                min_tier: def.min_tier,
                render: def.render,
                cull_same,
                interact: def.interact,
                tiles,
            };
        }

        Self {
            table,
            texture_files,
            definitions: parsed.blocks,
            by_name,
            is_rom: false,
        }
    }

    #[inline(always)]
    pub fn get(&self, block_id: u8) -> &ResolvedBlock {
        &self.table[block_id as usize]
    }

    #[inline(always)]
    pub fn face_tile(&self, block_id: u8, world_face: Face, facing: Face) -> u32 {
        let local_face = world_face_to_local(world_face, facing);
        self.table[block_id as usize].tiles.faces[local_face.index()]
    }

    pub fn id_by_name(&self, name: &str) -> Option<u8> {
        if self.is_rom {
            if let Some(rom_id) = lookup_slug(SLUG_INDEX, name) {
                if let Some(block_idx) = rom_id.block_index() {
                    return u8::try_from(block_idx).ok().filter(|&id| id != BLOCK_AIR);
                }
                if let Some(item_idx) = rom_id.item_index()
                    && let Some(block_id) = ITEM_ROM.get(item_idx).and_then(|e| e.places_block)
                    && let Ok(id_u8) = u8::try_from(block_id.0)
                    && id_u8 != BLOCK_AIR
                    && BLOCK_ROM.get(id_u8 as usize).is_some_and(|e| e.slug == name)
                {
                    return Some(id_u8);
                }
            }
            // WHY: Some block slugs (e.g. `"brick"`) collide with non-block item slugs in
            // `SLUG_INDEX`, which resolves to the item `RomId` rather than the block entry.
            return BLOCK_ROM
                .iter()
                .skip(1)
                .find(|entry| entry.slug == name)
                .and_then(|entry| u8::try_from(entry.id.0).ok());
        }
        self.by_name.get(name).copied()
    }

    pub fn name(&self, block_id: u8) -> Option<&str> {
        if self.is_rom {
            if block_id == BLOCK_AIR {
                return None;
            }
            return BLOCK_ROM
                .get(block_id as usize)
                .filter(|entry| entry.id.0 == block_id as u16)
                .map(|entry| entry.slug);
        }
        self.definitions
            .iter()
            .find(|def| def.id == block_id)
            .map(|def| def.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    use crate::ITEMS_JSON_PATH;
    #[cfg(not(target_arch = "wasm32"))]
    use std::path::PathBuf;

    #[cfg(not(target_arch = "wasm32"))]
    fn workspace_asset(rel: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel)
    }

    fn load_registries() -> (BlockRegistry, ItemRegistry) {
        (BlockRegistry::default(), ItemRegistry::default())
    }

    #[test]
    fn rom_block_registry_zero_fs_lookups_and_shadowed_brick() {
        let blocks = BlockRegistry::new();
        assert_eq!(blocks.id_by_name("air"), None);
        assert_eq!(blocks.name(BLOCK_AIR), None);
        assert_eq!(blocks.id_by_name("stone"), Some(BLOCK_STONE));
        assert_eq!(blocks.name(BLOCK_STONE), Some("stone"));
        assert_eq!(blocks.id_by_name("brick"), Some(BLOCK_BRICK));
        assert_eq!(blocks.name(BLOCK_BRICK), Some("brick"));
        assert_eq!(blocks.id_by_name("brick_block"), None);
        assert!(blocks.get(BLOCK_STONE).defined);
        assert!(!blocks.get(BLOCK_AIR).defined);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn json_override_still_loads_on_native() {
        let blocks = BlockRegistry::load_from_file(workspace_asset(BLOCKS_JSON_PATH));
        let items = ItemRegistry::load_from_file(workspace_asset(ITEMS_JSON_PATH));
        assert!(blocks.get(BLOCK_STONE).defined);
        assert!(items.id_by_name("iron_pickaxe").is_some());
    }

    fn item_kind(items: &ItemRegistry, name: &str) -> Option<ItemKind> {
        Some(ItemKind::Item(
            items
                .id_by_name(name)
                .unwrap_or_else(|| panic!("missing test item '{name}'")),
        ))
    }

    #[test]
    fn tool_material_stats_and_armor_durability_loaded() {
        let (_blocks, items) = load_registries();

        let expected_picks = [
            ("wooden_pickaxe", 1u8, 2.0f32, 59u16),
            ("golden_pickaxe", 1, 12.0, 32),
            ("stone_pickaxe", 2, 4.0, 131),
            ("copper_pickaxe", 2, 5.0, 190),
            ("iron_pickaxe", 3, 6.0, 250),
            ("diamond_pickaxe", 4, 8.0, 1561),
        ];

        for (name, tier, speed, durability) in expected_picks {
            let id = items.id_by_name(name).expect(name);
            let def = items.get(id).expect(name);
            assert_eq!(def.tool_type, Some(ToolKind::Pickaxe), "{name}");
            assert_eq!(def.harvest_tier, tier, "{name}");
            assert!((def.mining_speed - speed).abs() < 1e-6, "{name}");
            assert_eq!(def.max_durability, durability, "{name}");
        }

        let armor_prefixes = ["leather", "copper", "iron", "golden", "diamond"];
        let armor_slots = ["helmet", "chestplate", "leggings", "boots"];
        for prefix in armor_prefixes {
            for slot in armor_slots {
                let name = format!("{prefix}_{slot}");
                let id = items.id_by_name(&name).expect(&name);
                let def = items.get(id).expect(&name);
                assert!(def.tool_type.is_none(), "{name} should not be a mining tool");
                assert!(def.max_durability > 0, "{name} should have durability");
            }
        }
    }

    #[test]
    fn harvest_gates_and_gold_wood_tier_limit() {
        let (blocks, items) = load_registries();

        let wood_pick = item_kind(&items, "wooden_pickaxe");
        let gold_pick = item_kind(&items, "golden_pickaxe");
        let stone_pick = item_kind(&items, "stone_pickaxe");
        let copper_pick = item_kind(&items, "copper_pickaxe");
        let iron_pick = item_kind(&items, "iron_pickaxe");
        let diamond_pick = item_kind(&items, "diamond_pickaxe");
        let wood_axe = item_kind(&items, "wooden_axe");

        // Tier 0 (hand): dirt and oak logs can be harvested bare-handed or with any tool.
        assert!(can_harvest_block(blocks.get(BLOCK_DIRT), None, &items));
        assert!(can_harvest_block(blocks.get(BLOCK_OAK_LOG), None, &items));

        // Tier 1 (Wood/Gold): stone & coal ore.
        let stone = blocks.get(BLOCK_STONE);
        assert!(!can_harvest_block(stone, None, &items));
        assert!(!can_harvest_block(stone, wood_axe, &items));
        assert!(can_harvest_block(stone, wood_pick, &items));
        assert!(can_harvest_block(stone, gold_pick, &items));

        // Tier 2 (Stone/Copper): iron ore & copper ore — Gold is capped at Wood tier.
        for ore_id in [BLOCK_IRON_ORE, BLOCK_COPPER_ORE, BLOCK_LAPIS_ORE] {
            let ore = blocks.get(ore_id);
            assert!(!can_harvest_block(ore, wood_pick, &items));
            assert!(!can_harvest_block(ore, gold_pick, &items));
            assert!(can_harvest_block(ore, stone_pick, &items));
            assert!(can_harvest_block(ore, copper_pick, &items));
            assert!(can_harvest_block(ore, iron_pick, &items));
        }

        // Tier 3 (Iron): diamond ore & gold ore.
        for ore_id in [BLOCK_DIAMOND_ORE, BLOCK_GOLD_ORE, BLOCK_REDSTONE_ORE] {
            let ore = blocks.get(ore_id);
            assert!(!can_harvest_block(ore, stone_pick, &items));
            assert!(!can_harvest_block(ore, copper_pick, &items));
            assert!(!can_harvest_block(ore, gold_pick, &items));
            assert!(can_harvest_block(ore, iron_pick, &items));
            assert!(can_harvest_block(ore, diamond_pick, &items));
        }

        // Tier 4 (Diamond): obsidian.
        let obsidian = blocks.get(BLOCK_OBSIDIAN);
        assert!(!can_harvest_block(obsidian, None, &items));
        assert!(!can_harvest_block(obsidian, gold_pick, &items));
        assert!(!can_harvest_block(obsidian, iron_pick, &items));
        assert!(can_harvest_block(obsidian, diamond_pick, &items));
    }

    #[test]
    fn break_ticks_tool_speeds_obsidian_instant_and_bedrock() {
        let (blocks, items) = load_registries();

        let wood_pick = item_kind(&items, "wooden_pickaxe");
        let stone_pick = item_kind(&items, "stone_pickaxe");
        let copper_pick = item_kind(&items, "copper_pickaxe");
        let iron_pick = item_kind(&items, "iron_pickaxe");
        let diamond_pick = item_kind(&items, "diamond_pickaxe");
        let gold_pick = item_kind(&items, "golden_pickaxe");
        let diamond_shovel = item_kind(&items, "diamond_shovel");

        // Stone (hardness 1.5, pickaxe, min_tier 1):
        let stone = blocks.get(BLOCK_STONE);
        assert_eq!(compute_break_ticks(stone, None, &items), Some(150));
        assert_eq!(compute_break_ticks(stone, diamond_shovel, &items), Some(150));
        assert_eq!(compute_break_ticks(stone, wood_pick, &items), Some(23));
        assert_eq!(compute_break_ticks(stone, stone_pick, &items), Some(12));
        assert_eq!(compute_break_ticks(stone, copper_pick, &items), Some(9));
        assert_eq!(compute_break_ticks(stone, iron_pick, &items), Some(8));
        assert_eq!(compute_break_ticks(stone, diamond_pick, &items), Some(6));
        assert_eq!(compute_break_ticks(stone, gold_pick, &items), Some(4));

        // Obsidian (hardness 50.0, pickaxe, min_tier 4):
        let obsidian = blocks.get(BLOCK_OBSIDIAN);
        assert_eq!(compute_break_ticks(obsidian, None, &items), Some(5000));
        assert_eq!(compute_break_ticks(obsidian, iron_pick, &items), Some(834));
        assert_eq!(
            compute_break_ticks(obsidian, diamond_pick, &items),
            Some(188)
        );

        // Instant break (hardness 0.0):
        let sugarcane = blocks.get(BLOCK_SUGARCANE);
        assert_eq!(compute_break_ticks(sugarcane, None, &items), Some(0));

        // Unbreakable bedrock (hardness < 0.0):
        let bedrock = blocks.get(BLOCK_BEDROCK);
        assert!(bedrock.is_unbreakable());
        assert!(!can_harvest_block(bedrock, diamond_pick, &items));
        assert_eq!(compute_break_ticks(bedrock, diamond_pick, &items), None);
    }
}
