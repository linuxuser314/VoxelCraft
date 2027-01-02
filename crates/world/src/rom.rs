// KEEP: Re-exported from `assetgen` so `world::rom::*` and `world::*` stay intact
// while `assetgen::types` acts as the single source of truth.
pub use assetgen::types::{
    BlockRomEntry, ItemRomEntry, MobBehavior, MobDef, RomId, lookup_slug,
};
