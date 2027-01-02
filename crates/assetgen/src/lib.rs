//! Single-source-of-truth block/item/ROM data and deterministic in-memory 16x16 RGBA
//! texture atlas synthesizer for VoxelCraft with zero `std::fs` reads.

pub mod block_ids;
pub mod blocks_natural;
pub mod blocks_wood_crops;
pub mod blocks_workstations;
pub mod canvas;
pub mod items_food_tools;
pub mod items_materials;
pub mod rom_data;
pub mod smelting;
pub mod tags;
pub mod types;

pub use block_ids::*;
pub use rom_data::*;
pub use smelting::*;
pub use tags::*;
pub use types::*;

use canvas::{Canvas, Rgb, SIZE};

pub const ATLAS_TILE_SIZE: u32 = SIZE as u32;
pub const ATLAS_TILE_BYTES: usize = SIZE * SIZE * 4;

/// Synthesized `16x16` RGBA texture atlas packed as sequential layers:
/// `0..BLOCK_TEXTURE_COUNT` block faces, then `BLOCK_TEXTURE_COUNT..layers` item sprites.
#[derive(Clone, Debug)]
pub struct BakedAtlas {
    pub width: u32,
    pub height: u32,
    pub layers: u32,
    pub rgba: Vec<u8>,
}

impl BakedAtlas {
    /// Returns the raw `16x16x4` RGBA slice for `layer`, or `None` if out of bounds.
    #[inline]
    pub fn layer_rgba(&self, layer: u16) -> Option<&[u8]> {
        if (layer as u32) >= self.layers {
            return None;
        }
        let start = (layer as usize) * ATLAS_TILE_BYTES;
        self.rgba.get(start..start + ATLAS_TILE_BYTES)
    }
}

/// Lexicographically sorted block texture filenames matching `BTreeSet` ordering in `rom_gen.rs`.
pub const BLOCK_TEXTURE_FILES: &[&str] = &[
    "anvil_base.png",
    "anvil_side.png",
    "anvil_top.png",
    "barrel_bottom.png",
    "barrel_side.png",
    "barrel_top.png",
    "bedrock.png",
    "birch_leaves.png",
    "birch_log_side.png",
    "birch_log_top.png",
    "birch_planks.png",
    "birch_sapling.png",
    "blast_furnace_front.png",
    "blast_furnace_side.png",
    "blast_furnace_top.png",
    "bookshelf.png",
    "brewing_stand_side.png",
    "brewing_stand_top.png",
    "brick.png",
    "carrot_crop.png",
    "cartography_table_side1.png",
    "cartography_table_side2.png",
    "cartography_table_side3.png",
    "cartography_table_top.png",
    "cauldron_bottom.png",
    "cauldron_side.png",
    "cauldron_top.png",
    "chest_front.png",
    "chest_side.png",
    "chest_top.png",
    "coal_block.png",
    "coal_ore.png",
    "cobblestone.png",
    "composter_bottom.png",
    "composter_side.png",
    "composter_top.png",
    "copper_block.png",
    "copper_ore.png",
    "crafting_table_front.png",
    "crafting_table_side.png",
    "crafting_table_top.png",
    "deepslate.png",
    "deepslate_coal_ore.png",
    "deepslate_copper_ore.png",
    "deepslate_diamond_ore.png",
    "deepslate_emerald_ore.png",
    "deepslate_gold_ore.png",
    "deepslate_iron_ore.png",
    "deepslate_lapis_ore.png",
    "deepslate_redstone_ore.png",
    "deepslate_top.png",
    "diamond_block.png",
    "diamond_ore.png",
    "dirt.png",
    "emerald_block.png",
    "emerald_ore.png",
    "enchanting_table_side.png",
    "enchanting_table_top.png",
    "farmland_dry_top.png",
    "farmland_wet_top.png",
    "fletching_table_front.png",
    "fletching_table_side.png",
    "fletching_table_top.png",
    "furnace_front.png",
    "furnace_side.png",
    "furnace_top.png",
    "glass.png",
    "gold_block.png",
    "gold_ore.png",
    "grass_side.png",
    "grass_top.png",
    "gravel.png",
    "grindstone_side.png",
    "grindstone_top.png",
    "hay_block_side.png",
    "hay_block_top.png",
    "iron_block.png",
    "iron_ore.png",
    "lapis_block.png",
    "lapis_ore.png",
    "lectern_front.png",
    "lectern_side.png",
    "lectern_top.png",
    "loom_front.png",
    "loom_side.png",
    "loom_top.png",
    "oak_leaves.png",
    "oak_log_side.png",
    "oak_log_top.png",
    "oak_planks.png",
    "oak_sapling.png",
    "obsidian.png",
    "potato_crop.png",
    "raw_copper_block.png",
    "raw_gold_block.png",
    "raw_iron_block.png",
    "redstone_block.png",
    "redstone_ore.png",
    "sand.png",
    "smithing_table_bottom.png",
    "smithing_table_front.png",
    "smithing_table_side.png",
    "smithing_table_top.png",
    "smoker_bottom.png",
    "smoker_front.png",
    "smoker_side.png",
    "smoker_top.png",
    "smooth_stone.png",
    "spruce_leaves.png",
    "spruce_log_side.png",
    "spruce_log_top.png",
    "spruce_planks.png",
    "spruce_sapling.png",
    "stone.png",
    "stonecutter_bottom.png",
    "stonecutter_side.png",
    "stonecutter_top.png",
    "stripped_birch_log_side.png",
    "stripped_birch_log_top.png",
    "stripped_oak_log_side.png",
    "stripped_oak_log_top.png",
    "stripped_spruce_log_side.png",
    "stripped_spruce_log_top.png",
    "sugarcane.png",
    "water.png",
    "wheat_crop.png",
    "wood_planks.png",
];

/// Lexicographically sorted item texture filenames matching `BTreeSet` ordering in `rom_gen.rs`.
pub const ITEM_TEXTURE_FILES: &[&str] = &[
    "apple.png",
    "baked_potato.png",
    "blaze_powder.png",
    "blaze_rod.png",
    "book.png",
    "book_and_quill.png",
    "bread.png",
    "brick.png",
    "bucket.png",
    "carrot.png",
    "charcoal.png",
    "clay_ball.png",
    "coal.png",
    "copper_axe.png",
    "copper_boots.png",
    "copper_chestplate.png",
    "copper_helmet.png",
    "copper_hoe.png",
    "copper_ingot.png",
    "copper_leggings.png",
    "copper_nugget.png",
    "copper_pickaxe.png",
    "copper_shovel.png",
    "copper_sword.png",
    "diamond.png",
    "diamond_axe.png",
    "diamond_boots.png",
    "diamond_chestplate.png",
    "diamond_helmet.png",
    "diamond_hoe.png",
    "diamond_leggings.png",
    "diamond_pickaxe.png",
    "diamond_shovel.png",
    "diamond_sword.png",
    "emerald.png",
    "feather.png",
    "flint.png",
    "flint_and_steel.png",
    "glass_bottle.png",
    "gold_ingot.png",
    "gold_nugget.png",
    "golden_axe.png",
    "golden_boots.png",
    "golden_carrot.png",
    "golden_chestplate.png",
    "golden_helmet.png",
    "golden_hoe.png",
    "golden_leggings.png",
    "golden_pickaxe.png",
    "golden_shovel.png",
    "golden_sword.png",
    "ink_sac.png",
    "iron_axe.png",
    "iron_boots.png",
    "iron_chestplate.png",
    "iron_helmet.png",
    "iron_hoe.png",
    "iron_ingot.png",
    "iron_leggings.png",
    "iron_nugget.png",
    "iron_pickaxe.png",
    "iron_shovel.png",
    "iron_sword.png",
    "lapis_lazuli.png",
    "lava_bucket.png",
    "leather.png",
    "leather_boots.png",
    "leather_chestplate.png",
    "leather_helmet.png",
    "leather_leggings.png",
    "paper.png",
    "poisonous_potato.png",
    "potato.png",
    "raw_copper.png",
    "raw_gold.png",
    "raw_iron.png",
    "redstone.png",
    "shears.png",
    "stick.png",
    "stone_axe.png",
    "stone_hoe.png",
    "stone_pickaxe.png",
    "stone_shovel.png",
    "stone_sword.png",
    "string.png",
    "water_bucket.png",
    "wheat.png",
    "wheat_seeds.png",
    "wooden_axe.png",
    "wooden_hoe.png",
    "wooden_pickaxe.png",
    "wooden_shovel.png",
    "wooden_sword.png",
];

pub fn generate_block_texture(filename: &str) -> Option<Canvas> {
    blocks_natural::generate(filename)
        .or_else(|| blocks_wood_crops::generate(filename))
        .or_else(|| blocks_workstations::generate(filename))
}

pub fn generate_item_texture(filename: &str) -> Option<Canvas> {
    items_materials::generate(filename).or_else(|| items_food_tools::generate(filename))
}

/// Deterministic fallback tile used only if a filename lacks a bespoke painter.
pub fn fallback_tile(label: &str, opaque: bool) -> Canvas {
    let hash = label.bytes().enumerate().fold(0u64, |acc, (i, b)| {
        acc.wrapping_add((i as u64 + 1) * b as u64)
    });
    let base = Rgb(
        80 + ((hash.wrapping_mul(37)) % 150) as u8,
        80 + ((hash.wrapping_mul(73)) % 150) as u8,
        80 + ((hash.wrapping_mul(113)) % 150) as u8,
    );
    let accent = base.shift(36);
    let border = base.shift(-36);

    let mut c = if opaque {
        Canvas::new(base.opaque())
    } else {
        Canvas::transparent()
    };
    let margin = if opaque { 0 } else { 2 };
    for y in margin..(SIZE - margin) {
        for x in margin..(SIZE - margin) {
            let color =
                if x == margin || x == SIZE - 1 - margin || y == margin || y == SIZE - 1 - margin {
                    border.opaque()
                } else if (x + y) % 5 == 0 {
                    accent.opaque()
                } else {
                    base.opaque()
                };
            c.set(x, y, color);
        }
    }
    c
}

/// Synthesizes the complete block and item `16x16` RGBA atlas entirely in memory.
pub fn build_atlas() -> BakedAtlas {
    let layers = (BLOCK_TEXTURE_FILES.len() + ITEM_TEXTURE_FILES.len()) as u32;
    let mut rgba = Vec::with_capacity((layers as usize) * ATLAS_TILE_BYTES);

    for &fname in BLOCK_TEXTURE_FILES {
        let canvas = generate_block_texture(fname).unwrap_or_else(|| fallback_tile(fname, true));
        canvas.write_rgba_bytes(&mut rgba);
    }

    for &fname in ITEM_TEXTURE_FILES {
        let canvas = generate_item_texture(fname).unwrap_or_else(|| fallback_tile(fname, false));
        canvas.write_rgba_bytes(&mut rgba);
    }

    BakedAtlas {
        width: ATLAS_TILE_SIZE,
        height: ATLAS_TILE_SIZE,
        layers,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_lists_are_strictly_sorted() {
        for pair in BLOCK_TEXTURE_FILES.windows(2) {
            assert!(
                pair[0] < pair[1],
                "BLOCK_TEXTURE_FILES out of order: {:?} >= {:?}",
                pair[0],
                pair[1]
            );
        }
        for pair in ITEM_TEXTURE_FILES.windows(2) {
            assert!(
                pair[0] < pair[1],
                "ITEM_TEXTURE_FILES out of order: {:?} >= {:?}",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn build_atlas_covers_all_rom_layers_with_nonzero_rgba() {
        let atlas = build_atlas();
        assert_eq!(atlas.width, ATLAS_TILE_SIZE);
        assert_eq!(atlas.height, ATLAS_TILE_SIZE);
        assert_eq!(
            atlas.layers as usize,
            BLOCK_TEXTURE_FILES.len() + ITEM_TEXTURE_FILES.len()
        );
        assert_eq!(
            atlas.rgba.len(),
            (atlas.layers as usize) * ATLAS_TILE_BYTES
        );

        for blk in BLOCK_ROM {
            for &layer in &blk.face_textures {
                let slice = atlas
                    .layer_rgba(layer)
                    .expect("block face texture layer in bounds");
                assert!(
                    slice.iter().any(|&b| b != 0),
                    "block '{}' face layer {layer} is completely empty",
                    blk.slug
                );
            }
        }

        for item in ITEM_ROM {
            let slice = atlas
                .layer_rgba(item.texture_layer)
                .expect("item texture layer in bounds");
            assert!(
                slice.iter().any(|&b| b != 0),
                "item '{}' texture layer {} is completely empty",
                item.slug,
                item.texture_layer
            );
        }
    }
}
