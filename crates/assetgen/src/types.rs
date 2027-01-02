//! Shared pure data types and bit-15 `RomId` partitioning owned by `assetgen`.
//!
//! Re-exported verbatim by `world` so downstream crates share exact type identity
//! without creating a Cargo dependency cycle.

/// Tool classification shared between blocks (`preferred_tool`) and items (`tool_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolKind {
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    Sword,
    Shears,
}

/// Transparency / render-pass classification for blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RenderMode {
    /// Fully solid block; culls adjacent faces behind it.
    #[default]
    Opaque,
    /// Alpha-tested cutout (e.g. leaves, glass); discards alpha < 0.5 and writes depth.
    Cutout,
    /// Alpha-blended translucent (e.g. water, tinted glass); drawn back-to-front without depth writes.
    Translucent,
}

/// Right-click interaction behavior configured per block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlockInteraction {
    #[default]
    None,
    CraftingTable,
    Chest,
    Furnace,
    EnchantingTable,
    Anvil,
    BrewingStand,
}

/// Dense 16-bit identifier partitioned on bit 15 (`0x8000`) for 1-cycle dispatch:
/// - `0x0000`: Air / empty sentinel
/// - `0x0001..=0x7FFF`: Block ROM index (`BLOCK_ROM[id.0 as usize]`)
/// - `0x8000..=0xFFFF`: Item ROM index (`ITEM_ROM[(id.0 & 0x7FFF) as usize]`)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct RomId(pub u16);

impl RomId {
    pub const AIR: Self = Self(0);
    pub const ITEM_BIT: u16 = 0x8000;
    pub const INDEX_MASK: u16 = 0x7FFF;

    /// Constructs a block `RomId` from a 1-based `BLOCK_ROM` index (`1..=32767`).
    #[inline(always)]
    pub const fn block(index: u16) -> Option<Self> {
        if index == 0 || index > Self::INDEX_MASK {
            None
        } else {
            Some(Self(index))
        }
    }

    /// Constructs an item `RomId` from a 0-based `ITEM_ROM` index (`0..=32767`).
    #[inline(always)]
    pub const fn item(index: u16) -> Option<Self> {
        if index > Self::INDEX_MASK {
            None
        } else {
            Some(Self(Self::ITEM_BIT | index))
        }
    }

    #[inline(always)]
    pub const fn is_air(self) -> bool {
        self.0 == 0
    }

    #[inline(always)]
    pub const fn is_block(self) -> bool {
        (self.0 & Self::ITEM_BIT) == 0 && self.0 != 0
    }

    #[inline(always)]
    pub const fn is_item(self) -> bool {
        (self.0 & Self::ITEM_BIT) != 0
    }

    #[inline(always)]
    pub const fn block_index(self) -> Option<usize> {
        if self.is_block() {
            Some(self.0 as usize)
        } else {
            None
        }
    }

    #[inline(always)]
    pub const fn item_index(self) -> Option<usize> {
        if self.is_item() {
            Some((self.0 & Self::INDEX_MASK) as usize)
        } else {
            None
        }
    }
}

/// Compile-time `.rodata` block archetype record indexed by `RomId(1..=32767)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockRomEntry {
    pub id: RomId,
    pub slug: &'static str,
    pub hardness: f32,
    pub preferred_tool: Option<ToolKind>,
    pub min_tier: u8,
    pub render: RenderMode,
    pub cull_same: bool,
    pub interact: BlockInteraction,
    /// Per-face texture array layer indices `[+X, -X, +Y, -Y, +Z, -Z]`.
    pub face_textures: [u16; 6],
    /// Survival drop target (`None` = drops nothing).
    pub drop_rom: Option<RomId>,
    pub drop_count: u16,
    pub drop_xp: u16,
}

/// Compile-time `.rodata` item archetype record indexed by `(RomId.0 & 0x7FFF)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemRomEntry {
    pub id: RomId,
    pub slug: &'static str,
    pub texture_layer: u16,
    pub max_stack: u8,
    pub tool_type: Option<ToolKind>,
    pub harvest_tier: u8,
    pub mining_speed: f32,
    pub max_durability: u16,
    /// For placeable block-items, links to the corresponding `BLOCK_ROM` entry.
    pub places_block: Option<RomId>,
}

/// Recursive `.rodata` behavior node (zero `Box`/`Vec` allocations).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobBehavior {
    Idle { min_ms: u16, max_ms: u16 },
    WanderTurn { max_turn_deg: u16 },
    WalkForward { speed_x100: u16, duration_ms: u16 },
    HopLedge,
}

/// Compile-time `.rodata` mob definition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobDef {
    pub slug: &'static str,
    pub hitbox: [f32; 2],
    pub model_id: u16,
    pub max_health: u8,
    pub behaviors: &'static [MobBehavior],
}

/// Binary-searches a sorted `(slug, RomId)` ROM slice for commands and search bars.
pub fn lookup_slug(index: &[(&'static str, RomId)], slug: &str) -> Option<RomId> {
    index
        .binary_search_by_key(&slug, |&(k, _)| k)
        .ok()
        .map(|i| index[i].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_id_bit15_partitioning() {
        assert!(RomId::AIR.is_air());
        assert!(!RomId::AIR.is_block());
        assert!(!RomId::AIR.is_item());
        assert_eq!(RomId::AIR.block_index(), None);
        assert_eq!(RomId::AIR.item_index(), None);

        assert_eq!(RomId::block(0), None);
        assert_eq!(RomId::block(0x8000), None);
        let stone = RomId::block(1).unwrap();
        assert!(stone.is_block());
        assert!(!stone.is_item());
        assert_eq!(stone.block_index(), Some(1));
        assert_eq!(stone.item_index(), None);

        assert_eq!(RomId::item(0x8000), None);
        let coal = RomId::item(0).unwrap();
        assert!(coal.is_item());
        assert!(!coal.is_block());
        assert_eq!(coal.0, 0x8000);
        assert_eq!(coal.item_index(), Some(0));
        assert_eq!(coal.block_index(), None);

        let pick = RomId::item(40).unwrap();
        assert!(pick.is_item());
        assert_eq!(pick.0, 0x8000 | 40);
        assert_eq!(pick.item_index(), Some(40));
    }

    #[test]
    fn slug_lookup_binary_searches_sorted_index() {
        let index = [
            ("coal", RomId::item(1).unwrap()),
            ("cobblestone", RomId::item(100).unwrap()),
            ("iron_pickaxe", RomId::item(55).unwrap()),
        ];
        assert_eq!(lookup_slug(&index, "coal"), Some(RomId::item(1).unwrap()));
        assert_eq!(
            lookup_slug(&index, "cobblestone"),
            Some(RomId::item(100).unwrap())
        );
        assert_eq!(lookup_slug(&index, "missing"), None);
    }
}
