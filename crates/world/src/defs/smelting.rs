// KEEP: Re-exported from `assetgen::smelting` so `world::defs::smelting::*`, `world::defs::*`,
// and `world::*` stay intact while `assetgen::smelting` acts as the single source of truth.
pub use assetgen::smelting::{
    ConstFuelDef, ConstSmeltRecipe, FURNACE_SMELT_TICKS, SMELTING_FUELS, SMELTING_RECIPES,
};
