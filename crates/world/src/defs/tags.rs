// KEEP: Re-exported from `assetgen::tags` so `world::defs::tags::*`, `world::defs::*`,
// and `world::*` stay intact while `assetgen::tags` acts as the single source of truth.
// Note: `TAG_*` slices are now typed `&[RomId]` (Option A: `ItemKind` remains in `world`).
pub use assetgen::tags::*;
