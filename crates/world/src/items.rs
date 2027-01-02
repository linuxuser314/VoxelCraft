use crate::{ITEM_ROM, RomId, SLUG_INDEX, lookup_slug};
use std::sync::OnceLock;

pub const DEFAULT_ITEM_MAX_STACK: u16 = 64;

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

#[derive(Clone, Debug)]
pub struct ItemDef {
    pub id: u16,
    pub name: String,
    pub max_stack: u16,
    /// Optional tool category used for preferred-tool speedups and harvest tier checks.
    pub tool_type: Option<ToolKind>,
    /// Harvest tier (`0` = hand, `1` = wood/gold, `2` = stone/copper, `3` = iron, `4` = diamond).
    pub harvest_tier: u8,
    /// Mining speed multiplier when breaking blocks matching `tool_type` (defaults to `1.0`).
    pub mining_speed: f32,
    /// Maximum durability uses (`0` = non-durable / indestructible item).
    pub max_durability: u16,
}

fn rom_item_defs() -> &'static [ItemDef] {
    // WHY: `ItemDef` carries an owned `String` field so it cannot live directly in `.rodata`;
    // materializing once from `ITEM_ROM` keeps `ItemRegistry::new()` O(1) and `get()` zero-copy.
    static ROM_ITEM_DEFS: OnceLock<Box<[ItemDef]>> = OnceLock::new();
    ROM_ITEM_DEFS.get_or_init(|| {
        ITEM_ROM
            .iter()
            .map(|entry| ItemDef {
                id: entry.id.0,
                name: entry.slug.to_owned(),
                max_stack: (entry.max_stack as u16).max(1),
                tool_type: entry.tool_type,
                harvest_tier: entry.harvest_tier,
                mining_speed: entry.mining_speed,
                max_durability: entry.max_durability,
            })
            .collect::<Vec<_>>()
            .into_boxed_slice()
    })
}

/// Immutable runtime registry of items backed exclusively by `.rodata` (`ITEM_ROM` / `SLUG_INDEX`).
pub struct ItemRegistry {
    is_rom: bool,
}

impl Default for ItemRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ItemRegistry {
    /// Constructs a zero-`fs`, zero-allocation registry backed directly by `ITEM_ROM` and `SLUG_INDEX`.
    pub fn new() -> Self {
        Self { is_rom: true }
    }

    pub fn empty() -> Self {
        Self { is_rom: false }
    }

    #[inline]
    pub fn get(&self, id: u16) -> Option<&ItemDef> {
        if !self.is_rom {
            return None;
        }
        RomId(id)
            .item_index()
            .and_then(|idx| rom_item_defs().get(idx))
    }

    #[inline]
    pub fn id_by_name(&self, name: &str) -> Option<u16> {
        if !self.is_rom {
            return None;
        }
        lookup_slug(SLUG_INDEX, name)
            .filter(|id| id.is_item())
            .map(|id| id.0)
    }

    #[inline]
    pub fn max_stack(&self, id: u16) -> u16 {
        if !self.is_rom {
            return DEFAULT_ITEM_MAX_STACK;
        }
        RomId(id)
            .item_index()
            .and_then(|idx| ITEM_ROM.get(idx))
            .map(|entry| (entry.max_stack as u16).max(1))
            .unwrap_or(DEFAULT_ITEM_MAX_STACK)
    }

    /// Returns maximum durability uses for `id`, or `0` if unknown or non-durable.
    #[inline]
    pub fn max_durability(&self, id: u16) -> u16 {
        if !self.is_rom {
            return 0;
        }
        RomId(id)
            .item_index()
            .and_then(|idx| ITEM_ROM.get(idx))
            .map(|entry| entry.max_durability)
            .unwrap_or(0)
    }

    // KEEP: Used by Part 2 2D item instanced renderer to look up Texture2DArray layer.
    #[inline]
    pub fn tile(&self, id: u16) -> Option<u32> {
        if !self.is_rom {
            return None;
        }
        RomId(id)
            .item_index()
            .and_then(|idx| ITEM_ROM.get(idx))
            .map(|entry| entry.texture_layer as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_item_registry_zero_fs_lookups() {
        let items = ItemRegistry::default();
        assert_eq!(items.id_by_name("air"), None);
        assert!(items.get(0).is_none());
        assert!(items.get(1).is_none());

        let coal = items.id_by_name("coal").expect("coal slug");
        assert_eq!(coal, 0x8000);
        assert_eq!(items.max_stack(coal), 64);
        assert_eq!(items.max_durability(coal), 0);
        assert_eq!(items.tile(coal), Some(139));
        assert_eq!(items.get(coal).expect("coal def").name, "coal");

        let pick = items.id_by_name("iron_pickaxe").expect("iron_pickaxe slug");
        assert_eq!(pick, 0x8036);
        assert_eq!(items.max_stack(pick), 1);
        assert_eq!(items.max_durability(pick), 250);
        assert_eq!(items.get(pick).expect("pick def").tool_type, Some(ToolKind::Pickaxe));
    }

    #[test]
    fn empty_item_registry_has_no_entries() {
        let items = ItemRegistry::empty();
        assert_eq!(items.id_by_name("coal"), None);
        assert!(items.get(0x8000).is_none());
        assert_eq!(items.tile(0x8000), None);
    }
}
