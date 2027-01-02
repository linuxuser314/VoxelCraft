//! Single-source-of-truth `.rodata` tables for blocks, items, slug lookup, and smelting.
//!
// WIP: Seam 2 moves `world::defs::{tags, smelting, recipes}` here (reconciling `SMELTING_ROM`
// vs `SMELTING_RECIPES`), and Seam 3 replaces raw layer indices with typed `TextureId` keys.

use crate::types::{
    BlockInteraction as BI, BlockRomEntry, ItemRomEntry, RenderMode as RM, RomId, ToolKind as TK,
};

#[allow(clippy::too_many_arguments)]
const fn blk(
    id: u16,
    slug: &'static str,
    hardness: f32,
    preferred_tool: Option<TK>,
    min_tier: u8,
    render: RM,
    cull_same: bool,
    interact: BI,
    face_textures: [u16; 6],
    drop_rom: Option<u16>,
    drop_count: u16,
    drop_xp: u16,
) -> BlockRomEntry {
    BlockRomEntry {
        id: RomId(id),
        slug,
        hardness,
        preferred_tool,
        min_tier,
        render,
        cull_same,
        interact,
        face_textures,
        drop_rom: match drop_rom {
            Some(v) => Some(RomId(v)),
            None => None,
        },
        drop_count,
        drop_xp,
    }
}

#[allow(clippy::too_many_arguments)]
const fn itm(
    id: u16,
    slug: &'static str,
    texture_layer: u16,
    max_stack: u8,
    tool_type: Option<TK>,
    harvest_tier: u8,
    mining_speed: f32,
    max_durability: u16,
    places_block: Option<u16>,
) -> ItemRomEntry {
    ItemRomEntry {
        id: RomId(id),
        slug,
        texture_layer,
        max_stack,
        tool_type,
        harvest_tier,
        mining_speed,
        max_durability,
        places_block: match places_block {
            Some(v) => Some(RomId(v)),
            None => None,
        },
    }
}

/// Static `.rodata` block table indexed directly by `rom_id.0 as usize` (`0..=block_count`).
#[rustfmt::skip]
pub const BLOCK_ROM: &[BlockRomEntry] = &[
    blk(0x0000, "air", 0.0, None, 0, RM::Opaque, false, BI::None, [0; 6], None, 0, 0),
    blk(0x0001, "stone", 1.5, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [113; 6], Some(0x8086), 1, 0),
    blk(0x0002, "grass", 0.6, Some(TK::Shovel), 0, RM::Opaque, true, BI::None, [69, 69, 70, 53, 69, 69], Some(0x8061), 1, 0),
    blk(0x0003, "wood_planks", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [126; 6], Some(0x805F), 1, 0),
    blk(0x0004, "brick", 2.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [18; 6], Some(0x8060), 1, 0),
    blk(0x0005, "dirt", 0.5, Some(TK::Shovel), 0, RM::Opaque, true, BI::None, [53; 6], Some(0x8061), 1, 0),
    blk(0x0006, "oak_log", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [87, 87, 88, 88, 87, 87], Some(0x8062), 1, 0),
    blk(0x0007, "oak_leaves", 0.2, Some(TK::Shears), 0, RM::Cutout, false, BI::None, [86; 6], None, 0, 0),
    blk(0x0008, "glass", 0.3, None, 0, RM::Cutout, true, BI::None, [66; 6], None, 0, 0),
    blk(0x0009, "water", 0.0, None, 0, RM::Translucent, true, BI::None, [124; 6], None, 0, 0),
    blk(0x000A, "sand", 0.5, Some(TK::Shovel), 0, RM::Opaque, true, BI::None, [98; 6], Some(0x8066), 1, 0),
    blk(0x000B, "gravel", 0.6, Some(TK::Shovel), 0, RM::Opaque, true, BI::None, [71; 6], Some(0x8067), 1, 0),
    blk(0x000C, "deepslate", 3.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [41, 41, 50, 50, 41, 41], Some(0x8068), 1, 0),
    blk(0x000D, "bedrock", -1.0, None, 0, RM::Opaque, true, BI::None, [6; 6], None, 0, 0),
    blk(0x000E, "coal_ore", 3.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [31; 6], Some(0x8000), 1, 2),
    blk(0x000F, "iron_ore", 3.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [77; 6], Some(0x8001), 1, 0),
    blk(0x0010, "gold_ore", 3.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [68; 6], Some(0x8002), 1, 0),
    blk(0x0011, "diamond_ore", 3.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [52; 6], Some(0x8004), 1, 5),
    blk(0x0012, "redstone_ore", 3.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [97; 6], Some(0x8005), 4, 3),
    blk(0x0013, "lapis_ore", 3.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [79; 6], Some(0x8006), 4, 3),
    blk(0x0014, "emerald_ore", 3.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [55; 6], Some(0x8007), 1, 5),
    blk(0x0015, "copper_ore", 3.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [37; 6], Some(0x8003), 3, 0),
    blk(0x0016, "deepslate_coal_ore", 4.5, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [42; 6], Some(0x8000), 1, 2),
    blk(0x0017, "deepslate_iron_ore", 4.5, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [47; 6], Some(0x8001), 1, 0),
    blk(0x0018, "deepslate_gold_ore", 4.5, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [46; 6], Some(0x8002), 1, 0),
    blk(0x0019, "deepslate_diamond_ore", 4.5, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [44; 6], Some(0x8004), 1, 5),
    blk(0x001A, "deepslate_redstone_ore", 4.5, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [49; 6], Some(0x8005), 4, 3),
    blk(0x001B, "deepslate_lapis_ore", 4.5, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [48; 6], Some(0x8006), 4, 3),
    blk(0x001C, "deepslate_emerald_ore", 4.5, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [45; 6], Some(0x8007), 1, 5),
    blk(0x001D, "deepslate_copper_ore", 4.5, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [43; 6], Some(0x8003), 3, 0),
    blk(0x001E, "oak_planks", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [89; 6], Some(0x807A), 1, 0),
    blk(0x001F, "birch_log", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [8, 8, 9, 9, 8, 8], Some(0x807B), 1, 0),
    blk(0x0020, "birch_leaves", 0.2, Some(TK::Shears), 0, RM::Cutout, false, BI::None, [7; 6], None, 0, 0),
    blk(0x0021, "birch_planks", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [10; 6], Some(0x807D), 1, 0),
    blk(0x0022, "spruce_log", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [109, 109, 110, 110, 109, 109], Some(0x807E), 1, 0),
    blk(0x0023, "spruce_leaves", 0.2, Some(TK::Shears), 0, RM::Cutout, false, BI::None, [108; 6], None, 0, 0),
    blk(0x0024, "spruce_planks", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [111; 6], Some(0x8080), 1, 0),
    blk(0x0025, "crafting_table", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::CraftingTable, [38, 39, 40, 89, 38, 39], Some(0x8081), 1, 0),
    blk(0x0026, "sugarcane", 0.0, None, 0, RM::Cutout, false, BI::None, [123; 6], Some(0x8082), 1, 0),
    blk(0x0027, "farmland_dry", 0.6, Some(TK::Shovel), 0, RM::Opaque, true, BI::None, [53, 53, 58, 53, 53, 53], Some(0x8061), 1, 0),
    blk(0x0028, "farmland_wet", 0.6, Some(TK::Shovel), 0, RM::Opaque, true, BI::None, [53, 53, 59, 53, 53, 53], Some(0x8061), 1, 0),
    blk(0x0029, "obsidian", 50.0, Some(TK::Pickaxe), 4, RM::Opaque, true, BI::None, [91; 6], Some(0x8085), 1, 0),
    blk(0x002A, "cobblestone", 2.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [32; 6], Some(0x8086), 1, 0),
    blk(0x002B, "smooth_stone", 2.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [107; 6], Some(0x8087), 1, 0),
    blk(0x002C, "bookshelf", 1.5, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [15, 15, 89, 89, 15, 15], Some(0x8018), 3, 0),
    blk(0x002D, "hay_block", 0.5, Some(TK::Hoe), 0, RM::Opaque, true, BI::None, [74, 74, 75, 75, 74, 74], Some(0x8089), 1, 0),
    blk(0x002E, "chest", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::Chest, [28, 28, 29, 29, 27, 28], Some(0x808A), 1, 0),
    blk(0x002F, "furnace", 3.5, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::Furnace, [64, 64, 65, 65, 63, 64], Some(0x808B), 1, 0),
    blk(0x0030, "enchanting_table", 5.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::EnchantingTable, [56, 56, 57, 91, 56, 56], Some(0x808C), 1, 0),
    blk(0x0031, "anvil", 5.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::Anvil, [1, 1, 2, 0, 1, 1], Some(0x808D), 1, 0),
    blk(0x0032, "brewing_stand", 0.5, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::BrewingStand, [16, 16, 17, 32, 16, 16], Some(0x808E), 1, 0),
    blk(0x0033, "blast_furnace", 3.5, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [13, 13, 14, 14, 12, 13], Some(0x808F), 1, 0),
    blk(0x0034, "smoker", 3.5, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [105, 105, 106, 103, 104, 105], Some(0x8090), 1, 0),
    blk(0x0035, "cartography_table", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [22, 21, 23, 111, 20, 22], Some(0x8091), 1, 0),
    blk(0x0036, "fletching_table", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [60, 61, 62, 10, 60, 61], Some(0x8092), 1, 0),
    blk(0x0037, "grindstone", 2.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [72, 72, 73, 107, 72, 72], Some(0x8093), 1, 0),
    blk(0x0038, "lectern", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [81, 81, 82, 89, 80, 81], Some(0x8094), 1, 0),
    blk(0x0039, "loom", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [84, 84, 85, 89, 83, 84], Some(0x8095), 1, 0),
    blk(0x003A, "smithing_table", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [101, 101, 102, 99, 100, 101], Some(0x8096), 1, 0),
    blk(0x003B, "stonecutter", 3.5, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [115, 115, 116, 114, 115, 115], Some(0x8097), 1, 0),
    blk(0x003C, "barrel", 2.5, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [4, 4, 5, 3, 4, 4], Some(0x8098), 1, 0),
    blk(0x003D, "composter", 0.6, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [34, 34, 35, 33, 34, 34], Some(0x8099), 1, 0),
    blk(0x003E, "cauldron", 2.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [25, 25, 26, 24, 25, 25], Some(0x809A), 1, 0),
    blk(0x003F, "coal_block", 5.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [30; 6], Some(0x809B), 1, 0),
    blk(0x0040, "iron_block", 5.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [76; 6], Some(0x809C), 1, 0),
    blk(0x0041, "raw_iron_block", 5.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [95; 6], Some(0x809D), 1, 0),
    blk(0x0042, "gold_block", 3.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [67; 6], Some(0x809E), 1, 0),
    blk(0x0043, "raw_gold_block", 5.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [94; 6], Some(0x809F), 1, 0),
    blk(0x0044, "copper_block", 3.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [36; 6], Some(0x80A0), 1, 0),
    blk(0x0045, "raw_copper_block", 5.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [93; 6], Some(0x80A1), 1, 0),
    blk(0x0046, "diamond_block", 5.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [51; 6], Some(0x80A2), 1, 0),
    blk(0x0047, "emerald_block", 5.0, Some(TK::Pickaxe), 3, RM::Opaque, true, BI::None, [54; 6], Some(0x80A3), 1, 0),
    blk(0x0048, "lapis_block", 3.0, Some(TK::Pickaxe), 2, RM::Opaque, true, BI::None, [78; 6], Some(0x80A4), 1, 0),
    blk(0x0049, "redstone_block", 5.0, Some(TK::Pickaxe), 1, RM::Opaque, true, BI::None, [96; 6], Some(0x80A5), 1, 0),
    blk(0x004A, "stripped_oak_log", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [119, 119, 120, 120, 119, 119], Some(0x80A6), 1, 0),
    blk(0x004B, "stripped_birch_log", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [117, 117, 118, 118, 117, 117], Some(0x80A7), 1, 0),
    blk(0x004C, "stripped_spruce_log", 2.0, Some(TK::Axe), 0, RM::Opaque, true, BI::None, [121, 121, 122, 122, 121, 121], Some(0x80A8), 1, 0),
    blk(0x004D, "oak_sapling", 0.0, None, 0, RM::Cutout, false, BI::None, [90; 6], Some(0x80A9), 1, 0),
    blk(0x004E, "birch_sapling", 0.0, None, 0, RM::Cutout, false, BI::None, [11; 6], Some(0x80AA), 1, 0),
    blk(0x004F, "spruce_sapling", 0.0, None, 0, RM::Cutout, false, BI::None, [112; 6], Some(0x80AB), 1, 0),
    blk(0x0050, "wheat_crop", 0.0, None, 0, RM::Cutout, false, BI::None, [125; 6], Some(0x801E), 1, 0),
    blk(0x0051, "carrot_crop", 0.0, None, 0, RM::Cutout, false, BI::None, [19; 6], Some(0x8020), 1, 0),
    blk(0x0052, "potato_crop", 0.0, None, 0, RM::Cutout, false, BI::None, [92; 6], Some(0x8022), 1, 0),
];

/// Static `.rodata` item table indexed directly by `(rom_id.0 & 0x7FFF) as usize`.
#[rustfmt::skip]
pub const ITEM_ROM: &[ItemRomEntry] = &[
    itm(0x8000, "coal", 139, 64, None, 0, 1.0, 0, None),
    itm(0x8001, "raw_iron", 202, 64, None, 0, 1.0, 0, None),
    itm(0x8002, "raw_gold", 201, 64, None, 0, 1.0, 0, None),
    itm(0x8003, "raw_copper", 200, 64, None, 0, 1.0, 0, None),
    itm(0x8004, "diamond", 151, 64, None, 0, 1.0, 0, None),
    itm(0x8005, "redstone", 203, 64, None, 0, 1.0, 0, None),
    itm(0x8006, "lapis_lazuli", 190, 64, None, 0, 1.0, 0, None),
    itm(0x8007, "emerald", 161, 64, None, 0, 1.0, 0, None),
    itm(0x8008, "iron_ingot", 184, 64, None, 0, 1.0, 0, None),
    itm(0x8009, "iron_nugget", 186, 64, None, 0, 1.0, 0, None),
    itm(0x800A, "gold_ingot", 166, 64, None, 0, 1.0, 0, None),
    itm(0x800B, "gold_nugget", 167, 64, None, 0, 1.0, 0, None),
    itm(0x800C, "copper_ingot", 145, 64, None, 0, 1.0, 0, None),
    itm(0x800D, "copper_nugget", 147, 64, None, 0, 1.0, 0, None),
    itm(0x800E, "charcoal", 137, 64, None, 0, 1.0, 0, None),
    itm(0x800F, "stick", 205, 64, None, 0, 1.0, 0, None),
    itm(0x8010, "flint", 163, 64, None, 0, 1.0, 0, None),
    itm(0x8011, "clay_ball", 138, 64, None, 0, 1.0, 0, None),
    itm(0x8012, "brick", 134, 64, None, 0, 1.0, 0, None),
    itm(0x8013, "blaze_rod", 130, 64, None, 0, 1.0, 0, None),
    itm(0x8014, "blaze_powder", 129, 64, None, 0, 1.0, 0, None),
    itm(0x8015, "glass_bottle", 165, 64, None, 0, 1.0, 0, None),
    itm(0x8016, "paper", 197, 64, None, 0, 1.0, 0, None),
    itm(0x8017, "leather", 192, 64, None, 0, 1.0, 0, None),
    itm(0x8018, "book", 131, 64, None, 0, 1.0, 0, None),
    itm(0x8019, "feather", 162, 64, None, 0, 1.0, 0, None),
    itm(0x801A, "ink_sac", 178, 64, None, 0, 1.0, 0, None),
    itm(0x801B, "book_and_quill", 132, 64, None, 0, 1.0, 0, None),
    itm(0x801C, "string", 211, 64, None, 0, 1.0, 0, None),
    itm(0x801D, "wheat_seeds", 214, 64, None, 0, 1.0, 0, None),
    itm(0x801E, "wheat", 213, 64, None, 0, 1.0, 0, None),
    itm(0x801F, "bread", 133, 64, None, 0, 1.0, 0, None),
    itm(0x8020, "carrot", 136, 64, None, 0, 1.0, 0, None),
    itm(0x8021, "golden_carrot", 170, 64, None, 0, 1.0, 0, None),
    itm(0x8022, "potato", 199, 64, None, 0, 1.0, 0, None),
    itm(0x8023, "baked_potato", 128, 64, None, 0, 1.0, 0, None),
    itm(0x8024, "poisonous_potato", 198, 64, None, 0, 1.0, 0, None),
    itm(0x8025, "apple", 127, 64, None, 0, 1.0, 0, None),
    itm(0x8026, "wooden_sword", 219, 1, Some(TK::Sword), 1, 2.0, 59, None),
    itm(0x8027, "wooden_pickaxe", 217, 1, Some(TK::Pickaxe), 1, 2.0, 59, None),
    itm(0x8028, "wooden_axe", 215, 1, Some(TK::Axe), 1, 2.0, 59, None),
    itm(0x8029, "wooden_shovel", 218, 1, Some(TK::Shovel), 1, 2.0, 59, None),
    itm(0x802A, "wooden_hoe", 216, 1, Some(TK::Hoe), 1, 2.0, 59, None),
    itm(0x802B, "stone_sword", 210, 1, Some(TK::Sword), 2, 4.0, 131, None),
    itm(0x802C, "stone_pickaxe", 208, 1, Some(TK::Pickaxe), 2, 4.0, 131, None),
    itm(0x802D, "stone_axe", 206, 1, Some(TK::Axe), 2, 4.0, 131, None),
    itm(0x802E, "stone_shovel", 209, 1, Some(TK::Shovel), 2, 4.0, 131, None),
    itm(0x802F, "stone_hoe", 207, 1, Some(TK::Hoe), 2, 4.0, 131, None),
    itm(0x8030, "copper_sword", 150, 1, Some(TK::Sword), 2, 5.0, 190, None),
    itm(0x8031, "copper_pickaxe", 148, 1, Some(TK::Pickaxe), 2, 5.0, 190, None),
    itm(0x8032, "copper_axe", 140, 1, Some(TK::Axe), 2, 5.0, 190, None),
    itm(0x8033, "copper_shovel", 149, 1, Some(TK::Shovel), 2, 5.0, 190, None),
    itm(0x8034, "copper_hoe", 144, 1, Some(TK::Hoe), 2, 5.0, 190, None),
    itm(0x8035, "iron_sword", 189, 1, Some(TK::Sword), 3, 6.0, 250, None),
    itm(0x8036, "iron_pickaxe", 187, 1, Some(TK::Pickaxe), 3, 6.0, 250, None),
    itm(0x8037, "iron_axe", 179, 1, Some(TK::Axe), 3, 6.0, 250, None),
    itm(0x8038, "iron_shovel", 188, 1, Some(TK::Shovel), 3, 6.0, 250, None),
    itm(0x8039, "iron_hoe", 183, 1, Some(TK::Hoe), 3, 6.0, 250, None),
    itm(0x803A, "golden_sword", 177, 1, Some(TK::Sword), 1, 12.0, 32, None),
    itm(0x803B, "golden_pickaxe", 175, 1, Some(TK::Pickaxe), 1, 12.0, 32, None),
    itm(0x803C, "golden_axe", 168, 1, Some(TK::Axe), 1, 12.0, 32, None),
    itm(0x803D, "golden_shovel", 176, 1, Some(TK::Shovel), 1, 12.0, 32, None),
    itm(0x803E, "golden_hoe", 173, 1, Some(TK::Hoe), 1, 12.0, 32, None),
    itm(0x803F, "diamond_sword", 160, 1, Some(TK::Sword), 4, 8.0, 1561, None),
    itm(0x8040, "diamond_pickaxe", 158, 1, Some(TK::Pickaxe), 4, 8.0, 1561, None),
    itm(0x8041, "diamond_axe", 152, 1, Some(TK::Axe), 4, 8.0, 1561, None),
    itm(0x8042, "diamond_shovel", 159, 1, Some(TK::Shovel), 4, 8.0, 1561, None),
    itm(0x8043, "diamond_hoe", 156, 1, Some(TK::Hoe), 4, 8.0, 1561, None),
    itm(0x8044, "leather_helmet", 195, 1, None, 0, 1.0, 55, None),
    itm(0x8045, "leather_chestplate", 194, 1, None, 0, 1.0, 80, None),
    itm(0x8046, "leather_leggings", 196, 1, None, 0, 1.0, 75, None),
    itm(0x8047, "leather_boots", 193, 1, None, 0, 1.0, 65, None),
    itm(0x8048, "copper_helmet", 143, 1, None, 0, 1.0, 121, None),
    itm(0x8049, "copper_chestplate", 142, 1, None, 0, 1.0, 176, None),
    itm(0x804A, "copper_leggings", 146, 1, None, 0, 1.0, 165, None),
    itm(0x804B, "copper_boots", 141, 1, None, 0, 1.0, 143, None),
    itm(0x804C, "iron_helmet", 182, 1, None, 0, 1.0, 165, None),
    itm(0x804D, "iron_chestplate", 181, 1, None, 0, 1.0, 240, None),
    itm(0x804E, "iron_leggings", 185, 1, None, 0, 1.0, 225, None),
    itm(0x804F, "iron_boots", 180, 1, None, 0, 1.0, 195, None),
    itm(0x8050, "golden_helmet", 172, 1, None, 0, 1.0, 77, None),
    itm(0x8051, "golden_chestplate", 171, 1, None, 0, 1.0, 112, None),
    itm(0x8052, "golden_leggings", 174, 1, None, 0, 1.0, 105, None),
    itm(0x8053, "golden_boots", 169, 1, None, 0, 1.0, 91, None),
    itm(0x8054, "diamond_helmet", 155, 1, None, 0, 1.0, 363, None),
    itm(0x8055, "diamond_chestplate", 154, 1, None, 0, 1.0, 528, None),
    itm(0x8056, "diamond_leggings", 157, 1, None, 0, 1.0, 495, None),
    itm(0x8057, "diamond_boots", 153, 1, None, 0, 1.0, 429, None),
    itm(0x8058, "shears", 204, 1, Some(TK::Shears), 0, 15.0, 238, None),
    itm(0x8059, "flint_and_steel", 164, 1, None, 0, 1.0, 64, None),
    itm(0x805A, "bucket", 135, 1, None, 0, 1.0, 0, None),
    itm(0x805B, "water_bucket", 212, 1, None, 0, 1.0, 0, None),
    itm(0x805C, "lava_bucket", 191, 1, None, 0, 1.0, 0, None),
    itm(0x805D, "stone", 113, 64, None, 0, 1.0, 0, Some(0x0001)),
    itm(0x805E, "grass", 69, 64, None, 0, 1.0, 0, Some(0x0002)),
    itm(0x805F, "wood_planks", 126, 64, None, 0, 1.0, 0, Some(0x0003)),
    itm(0x8060, "brick_block", 18, 64, None, 0, 1.0, 0, Some(0x0004)),
    itm(0x8061, "dirt", 53, 64, None, 0, 1.0, 0, Some(0x0005)),
    itm(0x8062, "oak_log", 87, 64, None, 0, 1.0, 0, Some(0x0006)),
    itm(0x8063, "oak_leaves", 86, 64, None, 0, 1.0, 0, Some(0x0007)),
    itm(0x8064, "glass", 66, 64, None, 0, 1.0, 0, Some(0x0008)),
    itm(0x8065, "water", 124, 64, None, 0, 1.0, 0, Some(0x0009)),
    itm(0x8066, "sand", 98, 64, None, 0, 1.0, 0, Some(0x000A)),
    itm(0x8067, "gravel", 71, 64, None, 0, 1.0, 0, Some(0x000B)),
    itm(0x8068, "deepslate", 41, 64, None, 0, 1.0, 0, Some(0x000C)),
    itm(0x8069, "bedrock", 6, 64, None, 0, 1.0, 0, Some(0x000D)),
    itm(0x806A, "coal_ore", 31, 64, None, 0, 1.0, 0, Some(0x000E)),
    itm(0x806B, "iron_ore", 77, 64, None, 0, 1.0, 0, Some(0x000F)),
    itm(0x806C, "gold_ore", 68, 64, None, 0, 1.0, 0, Some(0x0010)),
    itm(0x806D, "diamond_ore", 52, 64, None, 0, 1.0, 0, Some(0x0011)),
    itm(0x806E, "redstone_ore", 97, 64, None, 0, 1.0, 0, Some(0x0012)),
    itm(0x806F, "lapis_ore", 79, 64, None, 0, 1.0, 0, Some(0x0013)),
    itm(0x8070, "emerald_ore", 55, 64, None, 0, 1.0, 0, Some(0x0014)),
    itm(0x8071, "copper_ore", 37, 64, None, 0, 1.0, 0, Some(0x0015)),
    itm(0x8072, "deepslate_coal_ore", 42, 64, None, 0, 1.0, 0, Some(0x0016)),
    itm(0x8073, "deepslate_iron_ore", 47, 64, None, 0, 1.0, 0, Some(0x0017)),
    itm(0x8074, "deepslate_gold_ore", 46, 64, None, 0, 1.0, 0, Some(0x0018)),
    itm(0x8075, "deepslate_diamond_ore", 44, 64, None, 0, 1.0, 0, Some(0x0019)),
    itm(0x8076, "deepslate_redstone_ore", 49, 64, None, 0, 1.0, 0, Some(0x001A)),
    itm(0x8077, "deepslate_lapis_ore", 48, 64, None, 0, 1.0, 0, Some(0x001B)),
    itm(0x8078, "deepslate_emerald_ore", 45, 64, None, 0, 1.0, 0, Some(0x001C)),
    itm(0x8079, "deepslate_copper_ore", 43, 64, None, 0, 1.0, 0, Some(0x001D)),
    itm(0x807A, "oak_planks", 89, 64, None, 0, 1.0, 0, Some(0x001E)),
    itm(0x807B, "birch_log", 8, 64, None, 0, 1.0, 0, Some(0x001F)),
    itm(0x807C, "birch_leaves", 7, 64, None, 0, 1.0, 0, Some(0x0020)),
    itm(0x807D, "birch_planks", 10, 64, None, 0, 1.0, 0, Some(0x0021)),
    itm(0x807E, "spruce_log", 109, 64, None, 0, 1.0, 0, Some(0x0022)),
    itm(0x807F, "spruce_leaves", 108, 64, None, 0, 1.0, 0, Some(0x0023)),
    itm(0x8080, "spruce_planks", 111, 64, None, 0, 1.0, 0, Some(0x0024)),
    itm(0x8081, "crafting_table", 38, 64, None, 0, 1.0, 0, Some(0x0025)),
    itm(0x8082, "sugarcane", 123, 64, None, 0, 1.0, 0, Some(0x0026)),
    itm(0x8083, "farmland_dry", 53, 64, None, 0, 1.0, 0, Some(0x0027)),
    itm(0x8084, "farmland_wet", 53, 64, None, 0, 1.0, 0, Some(0x0028)),
    itm(0x8085, "obsidian", 91, 64, None, 0, 1.0, 0, Some(0x0029)),
    itm(0x8086, "cobblestone", 32, 64, None, 0, 1.0, 0, Some(0x002A)),
    itm(0x8087, "smooth_stone", 107, 64, None, 0, 1.0, 0, Some(0x002B)),
    itm(0x8088, "bookshelf", 15, 64, None, 0, 1.0, 0, Some(0x002C)),
    itm(0x8089, "hay_block", 74, 64, None, 0, 1.0, 0, Some(0x002D)),
    itm(0x808A, "chest", 27, 64, None, 0, 1.0, 0, Some(0x002E)),
    itm(0x808B, "furnace", 63, 64, None, 0, 1.0, 0, Some(0x002F)),
    itm(0x808C, "enchanting_table", 56, 64, None, 0, 1.0, 0, Some(0x0030)),
    itm(0x808D, "anvil", 1, 64, None, 0, 1.0, 0, Some(0x0031)),
    itm(0x808E, "brewing_stand", 16, 64, None, 0, 1.0, 0, Some(0x0032)),
    itm(0x808F, "blast_furnace", 12, 64, None, 0, 1.0, 0, Some(0x0033)),
    itm(0x8090, "smoker", 104, 64, None, 0, 1.0, 0, Some(0x0034)),
    itm(0x8091, "cartography_table", 20, 64, None, 0, 1.0, 0, Some(0x0035)),
    itm(0x8092, "fletching_table", 60, 64, None, 0, 1.0, 0, Some(0x0036)),
    itm(0x8093, "grindstone", 72, 64, None, 0, 1.0, 0, Some(0x0037)),
    itm(0x8094, "lectern", 80, 64, None, 0, 1.0, 0, Some(0x0038)),
    itm(0x8095, "loom", 83, 64, None, 0, 1.0, 0, Some(0x0039)),
    itm(0x8096, "smithing_table", 100, 64, None, 0, 1.0, 0, Some(0x003A)),
    itm(0x8097, "stonecutter", 115, 64, None, 0, 1.0, 0, Some(0x003B)),
    itm(0x8098, "barrel", 4, 64, None, 0, 1.0, 0, Some(0x003C)),
    itm(0x8099, "composter", 34, 64, None, 0, 1.0, 0, Some(0x003D)),
    itm(0x809A, "cauldron", 25, 64, None, 0, 1.0, 0, Some(0x003E)),
    itm(0x809B, "coal_block", 30, 64, None, 0, 1.0, 0, Some(0x003F)),
    itm(0x809C, "iron_block", 76, 64, None, 0, 1.0, 0, Some(0x0040)),
    itm(0x809D, "raw_iron_block", 95, 64, None, 0, 1.0, 0, Some(0x0041)),
    itm(0x809E, "gold_block", 67, 64, None, 0, 1.0, 0, Some(0x0042)),
    itm(0x809F, "raw_gold_block", 94, 64, None, 0, 1.0, 0, Some(0x0043)),
    itm(0x80A0, "copper_block", 36, 64, None, 0, 1.0, 0, Some(0x0044)),
    itm(0x80A1, "raw_copper_block", 93, 64, None, 0, 1.0, 0, Some(0x0045)),
    itm(0x80A2, "diamond_block", 51, 64, None, 0, 1.0, 0, Some(0x0046)),
    itm(0x80A3, "emerald_block", 54, 64, None, 0, 1.0, 0, Some(0x0047)),
    itm(0x80A4, "lapis_block", 78, 64, None, 0, 1.0, 0, Some(0x0048)),
    itm(0x80A5, "redstone_block", 96, 64, None, 0, 1.0, 0, Some(0x0049)),
    itm(0x80A6, "stripped_oak_log", 119, 64, None, 0, 1.0, 0, Some(0x004A)),
    itm(0x80A7, "stripped_birch_log", 117, 64, None, 0, 1.0, 0, Some(0x004B)),
    itm(0x80A8, "stripped_spruce_log", 121, 64, None, 0, 1.0, 0, Some(0x004C)),
    itm(0x80A9, "oak_sapling", 90, 64, None, 0, 1.0, 0, Some(0x004D)),
    itm(0x80AA, "birch_sapling", 11, 64, None, 0, 1.0, 0, Some(0x004E)),
    itm(0x80AB, "spruce_sapling", 112, 64, None, 0, 1.0, 0, Some(0x004F)),
    itm(0x80AC, "wheat_crop", 125, 64, None, 0, 1.0, 0, Some(0x0050)),
    itm(0x80AD, "carrot_crop", 19, 64, None, 0, 1.0, 0, Some(0x0051)),
    itm(0x80AE, "potato_crop", 92, 64, None, 0, 1.0, 0, Some(0x0052)),
];

/// Lexicographically sorted `(slug, RomId)` index for `O(log N)` binary search.
/// Placeable block slugs resolve to their holdable item `RomId`.
#[rustfmt::skip]
pub const SLUG_INDEX: &[(&'static str, RomId)] = &[
    ("air", RomId(0x0000)),
    ("anvil", RomId(0x808D)),
    ("apple", RomId(0x8025)),
    ("baked_potato", RomId(0x8023)),
    ("barrel", RomId(0x8098)),
    ("bedrock", RomId(0x8069)),
    ("birch_leaves", RomId(0x807C)),
    ("birch_log", RomId(0x807B)),
    ("birch_planks", RomId(0x807D)),
    ("birch_sapling", RomId(0x80AA)),
    ("blast_furnace", RomId(0x808F)),
    ("blaze_powder", RomId(0x8014)),
    ("blaze_rod", RomId(0x8013)),
    ("book", RomId(0x8018)),
    ("book_and_quill", RomId(0x801B)),
    ("bookshelf", RomId(0x8088)),
    ("bread", RomId(0x801F)),
    ("brewing_stand", RomId(0x808E)),
    ("brick", RomId(0x8012)),
    ("brick_block", RomId(0x8060)),
    ("bucket", RomId(0x805A)),
    ("carrot", RomId(0x8020)),
    ("carrot_crop", RomId(0x80AD)),
    ("cartography_table", RomId(0x8091)),
    ("cauldron", RomId(0x809A)),
    ("charcoal", RomId(0x800E)),
    ("chest", RomId(0x808A)),
    ("clay_ball", RomId(0x8011)),
    ("coal", RomId(0x8000)),
    ("coal_block", RomId(0x809B)),
    ("coal_ore", RomId(0x806A)),
    ("cobblestone", RomId(0x8086)),
    ("composter", RomId(0x8099)),
    ("copper_axe", RomId(0x8032)),
    ("copper_block", RomId(0x80A0)),
    ("copper_boots", RomId(0x804B)),
    ("copper_chestplate", RomId(0x8049)),
    ("copper_helmet", RomId(0x8048)),
    ("copper_hoe", RomId(0x8034)),
    ("copper_ingot", RomId(0x800C)),
    ("copper_leggings", RomId(0x804A)),
    ("copper_nugget", RomId(0x800D)),
    ("copper_ore", RomId(0x8071)),
    ("copper_pickaxe", RomId(0x8031)),
    ("copper_shovel", RomId(0x8033)),
    ("copper_sword", RomId(0x8030)),
    ("crafting_table", RomId(0x8081)),
    ("deepslate", RomId(0x8068)),
    ("deepslate_coal_ore", RomId(0x8072)),
    ("deepslate_copper_ore", RomId(0x8079)),
    ("deepslate_diamond_ore", RomId(0x8075)),
    ("deepslate_emerald_ore", RomId(0x8078)),
    ("deepslate_gold_ore", RomId(0x8074)),
    ("deepslate_iron_ore", RomId(0x8073)),
    ("deepslate_lapis_ore", RomId(0x8077)),
    ("deepslate_redstone_ore", RomId(0x8076)),
    ("diamond", RomId(0x8004)),
    ("diamond_axe", RomId(0x8041)),
    ("diamond_block", RomId(0x80A2)),
    ("diamond_boots", RomId(0x8057)),
    ("diamond_chestplate", RomId(0x8055)),
    ("diamond_helmet", RomId(0x8054)),
    ("diamond_hoe", RomId(0x8043)),
    ("diamond_leggings", RomId(0x8056)),
    ("diamond_ore", RomId(0x806D)),
    ("diamond_pickaxe", RomId(0x8040)),
    ("diamond_shovel", RomId(0x8042)),
    ("diamond_sword", RomId(0x803F)),
    ("dirt", RomId(0x8061)),
    ("emerald", RomId(0x8007)),
    ("emerald_block", RomId(0x80A3)),
    ("emerald_ore", RomId(0x8070)),
    ("enchanting_table", RomId(0x808C)),
    ("farmland_dry", RomId(0x8083)),
    ("farmland_wet", RomId(0x8084)),
    ("feather", RomId(0x8019)),
    ("fletching_table", RomId(0x8092)),
    ("flint", RomId(0x8010)),
    ("flint_and_steel", RomId(0x8059)),
    ("furnace", RomId(0x808B)),
    ("glass", RomId(0x8064)),
    ("glass_bottle", RomId(0x8015)),
    ("gold_block", RomId(0x809E)),
    ("gold_ingot", RomId(0x800A)),
    ("gold_nugget", RomId(0x800B)),
    ("gold_ore", RomId(0x806C)),
    ("golden_axe", RomId(0x803C)),
    ("golden_boots", RomId(0x8053)),
    ("golden_carrot", RomId(0x8021)),
    ("golden_chestplate", RomId(0x8051)),
    ("golden_helmet", RomId(0x8050)),
    ("golden_hoe", RomId(0x803E)),
    ("golden_leggings", RomId(0x8052)),
    ("golden_pickaxe", RomId(0x803B)),
    ("golden_shovel", RomId(0x803D)),
    ("golden_sword", RomId(0x803A)),
    ("grass", RomId(0x805E)),
    ("gravel", RomId(0x8067)),
    ("grindstone", RomId(0x8093)),
    ("hay_block", RomId(0x8089)),
    ("ink_sac", RomId(0x801A)),
    ("iron_axe", RomId(0x8037)),
    ("iron_block", RomId(0x809C)),
    ("iron_boots", RomId(0x804F)),
    ("iron_chestplate", RomId(0x804D)),
    ("iron_helmet", RomId(0x804C)),
    ("iron_hoe", RomId(0x8039)),
    ("iron_ingot", RomId(0x8008)),
    ("iron_leggings", RomId(0x804E)),
    ("iron_nugget", RomId(0x8009)),
    ("iron_ore", RomId(0x806B)),
    ("iron_pickaxe", RomId(0x8036)),
    ("iron_shovel", RomId(0x8038)),
    ("iron_sword", RomId(0x8035)),
    ("lapis_block", RomId(0x80A4)),
    ("lapis_lazuli", RomId(0x8006)),
    ("lapis_ore", RomId(0x806F)),
    ("lava_bucket", RomId(0x805C)),
    ("leather", RomId(0x8017)),
    ("leather_boots", RomId(0x8047)),
    ("leather_chestplate", RomId(0x8045)),
    ("leather_helmet", RomId(0x8044)),
    ("leather_leggings", RomId(0x8046)),
    ("lectern", RomId(0x8094)),
    ("loom", RomId(0x8095)),
    ("oak_leaves", RomId(0x8063)),
    ("oak_log", RomId(0x8062)),
    ("oak_planks", RomId(0x807A)),
    ("oak_sapling", RomId(0x80A9)),
    ("obsidian", RomId(0x8085)),
    ("paper", RomId(0x8016)),
    ("poisonous_potato", RomId(0x8024)),
    ("potato", RomId(0x8022)),
    ("potato_crop", RomId(0x80AE)),
    ("raw_copper", RomId(0x8003)),
    ("raw_copper_block", RomId(0x80A1)),
    ("raw_gold", RomId(0x8002)),
    ("raw_gold_block", RomId(0x809F)),
    ("raw_iron", RomId(0x8001)),
    ("raw_iron_block", RomId(0x809D)),
    ("redstone", RomId(0x8005)),
    ("redstone_block", RomId(0x80A5)),
    ("redstone_ore", RomId(0x806E)),
    ("sand", RomId(0x8066)),
    ("shears", RomId(0x8058)),
    ("smithing_table", RomId(0x8096)),
    ("smoker", RomId(0x8090)),
    ("smooth_stone", RomId(0x8087)),
    ("spruce_leaves", RomId(0x807F)),
    ("spruce_log", RomId(0x807E)),
    ("spruce_planks", RomId(0x8080)),
    ("spruce_sapling", RomId(0x80AB)),
    ("stick", RomId(0x800F)),
    ("stone", RomId(0x805D)),
    ("stone_axe", RomId(0x802D)),
    ("stone_hoe", RomId(0x802F)),
    ("stone_pickaxe", RomId(0x802C)),
    ("stone_shovel", RomId(0x802E)),
    ("stone_sword", RomId(0x802B)),
    ("stonecutter", RomId(0x8097)),
    ("string", RomId(0x801C)),
    ("stripped_birch_log", RomId(0x80A7)),
    ("stripped_oak_log", RomId(0x80A6)),
    ("stripped_spruce_log", RomId(0x80A8)),
    ("sugarcane", RomId(0x8082)),
    ("water", RomId(0x8065)),
    ("water_bucket", RomId(0x805B)),
    ("wheat", RomId(0x801E)),
    ("wheat_crop", RomId(0x80AC)),
    ("wheat_seeds", RomId(0x801D)),
    ("wood_planks", RomId(0x805F)),
    ("wooden_axe", RomId(0x8028)),
    ("wooden_hoe", RomId(0x802A)),
    ("wooden_pickaxe", RomId(0x8027)),
    ("wooden_shovel", RomId(0x8029)),
    ("wooden_sword", RomId(0x8026)),
];

/// Static `.rodata` furnace smelting recipes: `(input_item, output_item, cook_ticks, xp)`.
#[rustfmt::skip]
pub const SMELTING_ROM: &[(RomId, RomId, u16, f32)] = &[
    (RomId(0x8001), RomId(0x8008), 200, 0.7), // raw_iron -> iron_ingot
    (RomId(0x8002), RomId(0x800A), 200, 1.0), // raw_gold -> gold_ingot
    (RomId(0x8003), RomId(0x800C), 200, 0.7), // raw_copper -> copper_ingot
    (RomId(0x806B), RomId(0x8008), 200, 0.7), // iron_ore -> iron_ingot
    (RomId(0x8073), RomId(0x8008), 200, 0.7), // deepslate_iron_ore -> iron_ingot
    (RomId(0x806C), RomId(0x800A), 200, 1.0), // gold_ore -> gold_ingot
    (RomId(0x8074), RomId(0x800A), 200, 1.0), // deepslate_gold_ore -> gold_ingot
    (RomId(0x8071), RomId(0x800C), 200, 0.7), // copper_ore -> copper_ingot
    (RomId(0x8079), RomId(0x800C), 200, 0.7), // deepslate_copper_ore -> copper_ingot
    (RomId(0x806A), RomId(0x8000), 200, 0.1), // coal_ore -> coal
    (RomId(0x8072), RomId(0x8000), 200, 0.1), // deepslate_coal_ore -> coal
    (RomId(0x806D), RomId(0x8004), 200, 1.0), // diamond_ore -> diamond
    (RomId(0x8075), RomId(0x8004), 200, 1.0), // deepslate_diamond_ore -> diamond
    (RomId(0x8070), RomId(0x8007), 200, 1.0), // emerald_ore -> emerald
    (RomId(0x8078), RomId(0x8007), 200, 1.0), // deepslate_emerald_ore -> emerald
    (RomId(0x806F), RomId(0x8006), 200, 0.2), // lapis_ore -> lapis_lazuli
    (RomId(0x8077), RomId(0x8006), 200, 0.2), // deepslate_lapis_ore -> lapis_lazuli
    (RomId(0x806E), RomId(0x8005), 200, 0.7), // redstone_ore -> redstone
    (RomId(0x8076), RomId(0x8005), 200, 0.7), // deepslate_redstone_ore -> redstone
    (RomId(0x8086), RomId(0x805D), 200, 0.1), // cobblestone -> stone
    (RomId(0x805D), RomId(0x8087), 200, 0.1), // stone -> smooth_stone
    (RomId(0x8066), RomId(0x8064), 200, 0.1), // sand -> glass
    (RomId(0x8011), RomId(0x8012), 200, 0.3), // clay_ball -> brick
    (RomId(0x8062), RomId(0x800E), 200, 0.15), // oak_log -> charcoal
    (RomId(0x807B), RomId(0x800E), 200, 0.15), // birch_log -> charcoal
    (RomId(0x807E), RomId(0x800E), 200, 0.15), // spruce_log -> charcoal
    (RomId(0x80A6), RomId(0x800E), 200, 0.15), // stripped_oak_log -> charcoal
    (RomId(0x80A7), RomId(0x800E), 200, 0.15), // stripped_birch_log -> charcoal
    (RomId(0x80A8), RomId(0x800E), 200, 0.15), // stripped_spruce_log -> charcoal
    (RomId(0x8022), RomId(0x8023), 200, 0.35), // potato -> baked_potato
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::lookup_slug;

    #[test]
    fn block_rom_direct_indexing_and_air() {
        assert_eq!(BLOCK_ROM[0].id, RomId::AIR);
        assert_eq!(BLOCK_ROM[0].slug, "air");
        // WHY: `BLOCK_ROM[0]` is `RomId::AIR` (`0x0000`), and `RomId::is_block()` excludes 0.
        for (idx, entry) in BLOCK_ROM.iter().enumerate().skip(1) {
            assert_eq!(entry.id.0 as usize, idx);
            assert!(entry.id.is_block());
        }
    }

    #[test]
    fn item_rom_direct_indexing_and_placeable_links() {
        for (idx, entry) in ITEM_ROM.iter().enumerate() {
            assert!(entry.id.is_item());
            assert_eq!(entry.id.item_index(), Some(idx));
            if let Some(block_id) = entry.places_block {
                assert!(block_id.is_block() && !block_id.is_air());
                assert!((block_id.0 as usize) < BLOCK_ROM.len());
            }
        }
    }

    #[test]
    fn slug_index_strictly_sorted_and_unique() {
        for pair in SLUG_INDEX.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "SLUG_INDEX out of order or duplicate: {:?} >= {:?}",
                pair[0].0,
                pair[1].0
            );
        }
        let cobble = lookup_slug(SLUG_INDEX, "cobblestone").expect("cobblestone slug");
        assert!(cobble.is_item());
        let entry = &ITEM_ROM[cobble.item_index().unwrap()];
        assert_eq!(entry.places_block, Some(RomId(0x002A)));
        assert!(lookup_slug(SLUG_INDEX, "coal").is_some_and(RomId::is_item));
        assert_eq!(lookup_slug(SLUG_INDEX, "air"), Some(RomId::AIR));
    }

    #[test]
    fn smelting_rom_references_valid_items() {
        for &(input, output, cook_ticks, _xp) in SMELTING_ROM {
            assert!(input.is_item());
            assert!(output.is_item());
            assert!(input.item_index().unwrap() < ITEM_ROM.len());
            assert!(output.item_index().unwrap() < ITEM_ROM.len());
            assert!(cook_ticks > 0);
        }
    }
}
