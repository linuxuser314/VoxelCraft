// KEEP: Re-exported from `assetgen` so `world::generated_rom::*` and `world::*` stay intact
// while `assetgen::rom_data` acts as the single source of truth.
pub use assetgen::rom_data::{BLOCK_ROM, ITEM_ROM, SLUG_INDEX, SMELTING_ROM};
