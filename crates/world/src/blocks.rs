use rustc_hash::FxHashMap;
use serde::Deserialize;
use std::fs;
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
    /// Base mining duration in 1/20s ticks (`None`/`Some(0)` = instant, `u16::MAX` = unbreakable).
    #[serde(default)]
    pub mine_ticks: Option<u16>,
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

#[derive(Debug, Deserialize)]
struct BlocksFile {
    blocks: Vec<BlockDef>,
}

/// Compact runtime entry stored in a flat 256-slot table for O(1) meshing & gameplay lookups.
#[derive(Clone, Copy, Debug)]
pub struct ResolvedBlock {
    pub defined: bool,
    pub mine_ticks: Option<u16>,
    pub render: RenderMode,
    pub cull_same: bool,
    pub interact: BlockInteraction,
    pub tiles: BlockFaceTiles,
}

impl ResolvedBlock {
    const UNDEFINED: Self = Self {
        defined: false,
        mine_ticks: None,
        render: RenderMode::Opaque,
        cull_same: true,
        interact: BlockInteraction::None,
        tiles: BlockFaceTiles::all(0),
    };

    #[inline]
    pub const fn is_unbreakable(&self) -> bool {
        matches!(self.mine_ticks, Some(MINE_TICKS_UNBREAKABLE))
    }

    /// Returns mining duration in seconds (`Some(0.0)` = instant, `None` = unbreakable).
    #[inline]
    pub fn mine_duration_secs(&self) -> Option<f32> {
        match self.mine_ticks {
            None | Some(0) => Some(0.0),
            Some(MINE_TICKS_UNBREAKABLE) => None,
            Some(ticks) => Some(ticks as f32 * 0.05),
        }
    }
}

/// Runtime block registry loaded from `assets/blocks.json`.
/// Immutable after startup so Rayon meshing workers can share `&BlockRegistry` lock-free.
pub struct BlockRegistry {
    table: [ResolvedBlock; 256],
    pub texture_files: Vec<String>,
    pub definitions: Vec<BlockDef>,
    by_name: FxHashMap<String, u8>,
}

impl BlockRegistry {
    /// Loads and validates block definitions from a JSON file.
    /// Panics if the file is missing, unreadable, malformed, or contains conflicting IDs/names.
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
        self.by_name.get(name).copied()
    }

    pub fn name(&self, block_id: u8) -> Option<&str> {
        self.definitions
            .iter()
            .find(|def| def.id == block_id)
            .map(|def| def.name.as_str())
    }
}
