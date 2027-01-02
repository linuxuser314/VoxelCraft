//! Compile-time `.rodata` item/block tag slices owned by `assetgen`.
//!
// WHY: Blocks store direct `BLOCK_ROM` IDs (`RomId(BLOCK_* as u16)`) and pure items store
// bit-15 `ITEM_ROM` IDs (`RomId(0x80xx)`) so `world` maps `ItemKind::Block`/`ItemKind::Item`
// bijectively without hardcoding duplicate placeable block-item hex IDs.

use crate::block_ids::{
    BLOCK_BARREL, BLOCK_BIRCH_LOG, BLOCK_BIRCH_PLANKS, BLOCK_BIRCH_SAPLING, BLOCK_BOOKSHELF,
    BLOCK_CARTOGRAPHY_TABLE, BLOCK_CHEST, BLOCK_COBBLESTONE, BLOCK_COMPOSTER,
    BLOCK_CRAFTING_TABLE, BLOCK_DEEPSLATE, BLOCK_FLETCHING_TABLE, BLOCK_LECTERN, BLOCK_LOOM,
    BLOCK_OAK_LOG, BLOCK_OAK_PLANKS, BLOCK_OAK_SAPLING, BLOCK_SMITHING_TABLE, BLOCK_SPRUCE_LOG,
    BLOCK_SPRUCE_PLANKS, BLOCK_SPRUCE_SAPLING, BLOCK_STRIPPED_BIRCH_LOG, BLOCK_STRIPPED_OAK_LOG,
    BLOCK_STRIPPED_SPRUCE_LOG, BLOCK_WOOD,
};
use crate::types::RomId;

const fn blk(id: u8) -> RomId {
    assert!(id != 0, "block RomId must not be AIR");
    RomId(id as u16)
}

const fn itm(id: u16) -> RomId {
    assert!((id & RomId::ITEM_BIT) != 0, "item RomId must set ITEM_BIT");
    RomId(id)
}

pub const TAG_LOGS: &[RomId] = &[
    blk(BLOCK_OAK_LOG),
    blk(BLOCK_BIRCH_LOG),
    blk(BLOCK_SPRUCE_LOG),
    blk(BLOCK_STRIPPED_OAK_LOG),
    blk(BLOCK_STRIPPED_BIRCH_LOG),
    blk(BLOCK_STRIPPED_SPRUCE_LOG),
];

pub const TAG_PLANKS: &[RomId] = &[
    blk(BLOCK_OAK_PLANKS),
    blk(BLOCK_BIRCH_PLANKS),
    blk(BLOCK_SPRUCE_PLANKS),
    blk(BLOCK_WOOD),
];

pub const TAG_STONE_TOOL_MATERIALS: &[RomId] = &[blk(BLOCK_COBBLESTONE), blk(BLOCK_DEEPSLATE)];

pub const TAG_WOODEN_BLOCKS: &[RomId] = &[
    blk(BLOCK_CRAFTING_TABLE),
    blk(BLOCK_CHEST),
    blk(BLOCK_BARREL),
    blk(BLOCK_BOOKSHELF),
    blk(BLOCK_CARTOGRAPHY_TABLE),
    blk(BLOCK_FLETCHING_TABLE),
    blk(BLOCK_LECTERN),
    blk(BLOCK_LOOM),
    blk(BLOCK_SMITHING_TABLE),
    blk(BLOCK_COMPOSTER),
];

pub const TAG_WOODEN_TOOLS: &[RomId] = &[
    itm(0x8026), // wooden_sword
    itm(0x8027), // wooden_pickaxe
    itm(0x8028), // wooden_axe
    itm(0x8029), // wooden_shovel
    itm(0x802A), // wooden_hoe
];

pub const TAG_SAPLINGS: &[RomId] = &[
    blk(BLOCK_OAK_SAPLING),
    blk(BLOCK_BIRCH_SAPLING),
    blk(BLOCK_SPRUCE_SAPLING),
];

pub const TAG_IRON_GEAR: &[RomId] = &[
    itm(0x8035), // iron_sword
    itm(0x8036), // iron_pickaxe
    itm(0x8037), // iron_axe
    itm(0x8038), // iron_shovel
    itm(0x8039), // iron_hoe
    itm(0x804C), // iron_helmet
    itm(0x804D), // iron_chestplate
    itm(0x804E), // iron_leggings
    itm(0x804F), // iron_boots
];

pub const TAG_GOLDEN_GEAR: &[RomId] = &[
    itm(0x803A), // golden_sword
    itm(0x803B), // golden_pickaxe
    itm(0x803C), // golden_axe
    itm(0x803D), // golden_shovel
    itm(0x803E), // golden_hoe
    itm(0x8050), // golden_helmet
    itm(0x8051), // golden_chestplate
    itm(0x8052), // golden_leggings
    itm(0x8053), // golden_boots
];

pub const TAG_COPPER_GEAR: &[RomId] = &[
    itm(0x8030), // copper_sword
    itm(0x8031), // copper_pickaxe
    itm(0x8032), // copper_axe
    itm(0x8033), // copper_shovel
    itm(0x8034), // copper_hoe
    itm(0x8048), // copper_helmet
    itm(0x8049), // copper_chestplate
    itm(0x804A), // copper_leggings
    itm(0x804B), // copper_boots
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BLOCK_ROM, ITEM_ROM};

    fn assert_canonical_rom_id(id: RomId, tag_name: &str) {
        if let Some(block_idx) = id.block_index() {
            assert!(
                block_idx < BLOCK_ROM.len(),
                "{tag_name}: block RomId {id:?} out of bounds"
            );
        } else if let Some(item_idx) = id.item_index() {
            let entry = ITEM_ROM
                .get(item_idx)
                .unwrap_or_else(|| panic!("{tag_name}: item RomId {id:?} out of bounds"));
            assert_eq!(
                entry.places_block, None,
                "{tag_name}: placeable block-item '{id:?}' ('{}') must use block RomId",
                entry.slug
            );
        } else {
            panic!("{tag_name}: unexpected AIR RomId");
        }
    }

    #[test]
    fn all_tags_use_valid_unique_canonical_rom_ids() {
        let all_tags: &[(&str, &[RomId])] = &[
            ("TAG_LOGS", TAG_LOGS),
            ("TAG_PLANKS", TAG_PLANKS),
            ("TAG_STONE_TOOL_MATERIALS", TAG_STONE_TOOL_MATERIALS),
            ("TAG_WOODEN_BLOCKS", TAG_WOODEN_BLOCKS),
            ("TAG_WOODEN_TOOLS", TAG_WOODEN_TOOLS),
            ("TAG_SAPLINGS", TAG_SAPLINGS),
            ("TAG_IRON_GEAR", TAG_IRON_GEAR),
            ("TAG_GOLDEN_GEAR", TAG_GOLDEN_GEAR),
            ("TAG_COPPER_GEAR", TAG_COPPER_GEAR),
        ];

        for &(name, slice) in all_tags {
            assert!(!slice.is_empty(), "{name} must not be empty");
            for (i, &id) in slice.iter().enumerate() {
                assert_canonical_rom_id(id, name);
                for &other in &slice[i + 1..] {
                    assert_ne!(id, other, "{name} contains duplicate {id:?}");
                }
            }
        }
    }
}

