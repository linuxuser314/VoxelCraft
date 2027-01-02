use world::{
    BLOCK_AIR, BLOCK_BEDROCK, BLOCK_COAL_ORE, BLOCK_COPPER_ORE, BLOCK_DEEPSLATE,
    BLOCK_DEEPSLATE_COAL_ORE, BLOCK_DEEPSLATE_COPPER_ORE, BLOCK_DEEPSLATE_DIAMOND_ORE,
    BLOCK_DEEPSLATE_EMERALD_ORE, BLOCK_DEEPSLATE_GOLD_ORE, BLOCK_DEEPSLATE_IRON_ORE,
    BLOCK_DEEPSLATE_LAPIS_ORE, BLOCK_DEEPSLATE_REDSTONE_ORE, BLOCK_DIAMOND_ORE, BLOCK_DIRT,
    BLOCK_EMERALD_ORE, BLOCK_GOLD_ORE, BLOCK_GRASS, BLOCK_GRAVEL, BLOCK_IRON_ORE, BLOCK_LAPIS_ORE,
    BLOCK_REDSTONE_ORE, BLOCK_SAND, BLOCK_STONE, BLOCK_WATER,
};

use super::noise::{
    fbm_2d, hash2d_u32, hash3d, hash3d_u32, lerp, ridged_2d, smoothstep, value_noise_2d,
    value_noise_3d,
};
use super::{BEDROCK_MAX_Y, SEA_LEVEL, WORLD_HEIGHT};

const DEEPSLATE_MIN_BLEND_Y: i32 = 60;
const DEEPSLATE_MAX_BLEND_Y: i32 = 68;

// -----------------------------------------------------------------------------
// Terrain height, surface material, ravines, caves, strata & ore veins
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SurfaceKind {
    Grass,
    BeachSand,
    GravelPatch,
    OceanRock,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RavineColumn {
    path: f32,
    half_width: f32,
    floor_y: i32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ColumnSample {
    pub(super) height: i32,
    pub(super) surface: SurfaceKind,
    pub(super) dirt_depth: i32,
    pub(super) ravine: Option<RavineColumn>,
}

/// Returns terrain surface height in world voxel units around `SEA_LEVEL = 128`.
/// Generates post-1.8 style landmasses with scattered oceans, deep trenches
/// (occasionally reaching deepslate, never bedrock), rolling hills, and mountain ridges.
pub fn terrain_height(world_x: i32, world_z: i32, seed: u32) -> i32 {
    let basin = fbm_2d(world_x, world_z, 0.0028, 3, seed.wrapping_add(73));
    let hills = fbm_2d(world_x, world_z, 0.0085, 4, seed.wrapping_add(101));
    let ridge = ridged_2d(world_x, world_z, 0.0042, 3, seed.wrapping_add(211));
    let mtn_mask = smoothstep(
        0.50,
        0.78,
        fbm_2d(world_x, world_z, 0.0025, 2, seed.wrapping_add(307)),
    );

    let ocean_t = 1.0 - smoothstep(0.28, 0.48, basin);
    let trench = smoothstep(
        0.42,
        0.74,
        fbm_2d(world_x, world_z, 0.006, 2, seed.wrapping_add(409)),
    );

    // Gentle coastal shelf transitions smoothly into rolling hills and ridged peaks.
    let inland = smoothstep(0.47, 0.57, basin);
    let land_base = 128.5 + inland * (hills * 26.0) + (1.0 - inland) * (hills * 4.0);
    let land_mtn = inland * mtn_mask * ridge.powf(1.25) * 84.0;
    let land_h = land_base + land_mtn;

    let ocean_h =
        123.0 - ocean_t * 54.0 - (ocean_t * ocean_t) * trench * 36.0 + (hills - 0.5) * 10.0;

    let coast_blend = smoothstep(0.41, 0.49, basin);
    let h = lerp(ocean_h, land_h, coast_blend);
    (h.round() as i32).clamp(14, 235)
}

fn ravine_column(world_x: i32, world_z: i32, seed: u32) -> Option<RavineColumn> {
    let mask = fbm_2d(world_x, world_z, 0.0028, 2, seed.wrapping_add(509));
    if mask <= 0.65 {
        return None;
    }
    let strength = smoothstep(0.65, 0.79, mask);
    let path = fbm_2d(world_x, world_z, 0.0048, 3, seed.wrapping_add(501)) * 2.0 - 1.0;
    let half_width = 0.020 * strength;
    if path.abs() > half_width + 0.010 {
        return None;
    }
    let floor_n = fbm_2d(world_x, world_z, 0.004, 2, seed.wrapping_add(523));
    let floor_y = (46.0 + floor_n * 88.0).round() as i32; // 46..=134 (floods wherever y < 128)
    Some(RavineColumn {
        path,
        half_width,
        floor_y,
    })
}

pub(super) fn sample_column(world_x: i32, world_z: i32, seed: u32) -> ColumnSample {
    let height = terrain_height(world_x, world_z, seed);
    let patch_noise = fbm_2d(world_x, world_z, 0.032, 2, seed.wrapping_add(613));
    let beach_noise = fbm_2d(world_x, world_z, 0.022, 2, seed.wrapping_add(641));

    let surface = if height >= SEA_LEVEL {
        if height <= SEA_LEVEL + 3 && beach_noise > 0.36 {
            SurfaceKind::BeachSand
        } else if patch_noise > 0.72 {
            SurfaceKind::GravelPatch
        } else {
            SurfaceKind::Grass
        }
    } else if height >= SEA_LEVEL - 4 && beach_noise > 0.44 {
        SurfaceKind::BeachSand
    } else if patch_noise > 0.74 {
        SurfaceKind::GravelPatch
    } else {
        SurfaceKind::OceanRock
    };

    let dirt_depth = 3 + ((hash2d_u32(world_x, world_z, seed.wrapping_add(677)) & 1) as i32);
    let ravine = ravine_column(world_x, world_z, seed);

    ColumnSample {
        height,
        surface,
        dirt_depth,
        ravine,
    }
}

#[inline]
fn is_ravine_carved(
    world_x: i32,
    world_y: i32,
    world_z: i32,
    ravine: RavineColumn,
    seed: u32,
) -> bool {
    if world_y <= BEDROCK_MAX_Y || world_y < ravine.floor_y {
        return false;
    }
    // Slight vertical wobble and bottom taper for stepped canyon walls.
    let wobble = (value_noise_2d(
        world_y as f32 * 0.07,
        (world_x.wrapping_add(world_z)) as f32 * 0.02,
        seed.wrapping_add(547),
    ) - 0.5)
        * 0.011;
    let taper = smoothstep(
        ravine.floor_y as f32,
        (ravine.floor_y + 18) as f32,
        world_y as f32,
    );
    let width = ravine.half_width * (0.45 + 0.55 * taper);
    (ravine.path + wobble).abs() < width
}

#[inline]
fn is_cave_carved(world_x: i32, world_y: i32, world_z: i32, height: i32, seed: u32) -> bool {
    if world_y <= BEDROCK_MAX_Y {
        return false;
    }
    // WHY: Keep a 3-block ceiling below ocean floors so dry caves never open vertical water walls.
    if height < SEA_LEVEL && world_y >= height - 3 {
        return false;
    }

    // 1. Spaghetti tunnels via intersection of two zero-crossing 3D noise fields.
    let sx = world_x as f32 * 0.036;
    let sy = world_y as f32 * 0.056;
    let sz = world_z as f32 * 0.036;
    let a = value_noise_3d(sx, sy, sz, seed.wrapping_add(701)) * 2.0 - 1.0;
    if a.abs() < 0.145 {
        let b = value_noise_3d(sx, sy, sz, seed.wrapping_add(733)) * 2.0 - 1.0;
        if a * a + b * b < 0.0185 {
            return true;
        }
    }

    // 2. Deeper cheese caverns below y = 108.
    if world_y < 108 {
        let c = value_noise_3d(
            world_x as f32 * 0.024,
            world_y as f32 * 0.034,
            world_z as f32 * 0.024,
            seed.wrapping_add(769),
        );
        if c > 0.795 {
            return true;
        }
    }

    false
}

#[inline]
fn is_deepslate_layer(world_x: i32, world_y: i32, world_z: i32, seed: u32) -> bool {
    if world_y < DEEPSLATE_MIN_BLEND_Y {
        true
    } else if world_y > DEEPSLATE_MAX_BLEND_Y {
        false
    } else {
        // Linear probability dither across y = 60..=68 centered at y = 64.
        let t = (world_y - DEEPSLATE_MIN_BLEND_Y) as f32
            / (DEEPSLATE_MAX_BLEND_Y - DEEPSLATE_MIN_BLEND_Y + 1) as f32;
        hash3d(world_x, world_y, world_z, seed.wrapping_add(811)) >= t
    }
}

/// Stateless 4x4x4-cell 3D ore vein evaluator selecting stone vs. deepslate ore variants.
#[inline]
fn rock_or_ore(world_x: i32, world_y: i32, world_z: i32, deepslate: bool, seed: u32) -> u8 {
    let base_rock = if deepslate {
        BLOCK_DEEPSLATE
    } else {
        BLOCK_STONE
    };

    let cell_x = world_x.div_euclid(4);
    let cell_y = world_y.div_euclid(4);
    let cell_z = world_z.div_euclid(4);
    let h = hash3d_u32(cell_x, cell_y, cell_z, seed.wrapping_add(907));

    // ~75% of 4x4x4 rock cells contain no ore vein (single integer hash fast path).
    if (h & 0xFF) >= 64 {
        return base_rock;
    }

    let cx = cell_x * 4 + (((h >> 8) & 3) as i32);
    let cy = cell_y * 4 + (((h >> 10) & 3) as i32);
    let cz = cell_z * 4 + (((h >> 12) & 3) as i32);
    let dx = (world_x - cx) as f32;
    let dy = (world_y - cy) as f32;
    let dz = (world_z - cz) as f32;

    let kind_roll = ((h >> 16) % 100) as u32;
    let (ore_stone, ore_deep, radius_sq) = if world_y >= 100 && kind_roll < 6 {
        // Rare high-elevation emerald (1-2 block pockets)
        (BLOCK_EMERALD_ORE, BLOCK_DEEPSLATE_EMERALD_ORE, 1.05)
    } else if world_y <= 46 && kind_roll < 14 {
        (BLOCK_DIAMOND_ORE, BLOCK_DEEPSLATE_DIAMOND_ORE, 2.1)
    } else if world_y <= 66 && kind_roll < 30 {
        (BLOCK_REDSTONE_ORE, BLOCK_DEEPSLATE_REDSTONE_ORE, 2.6)
    } else if (10..=78).contains(&world_y) && kind_roll < 40 {
        (BLOCK_LAPIS_ORE, BLOCK_DEEPSLATE_LAPIS_ORE, 2.4)
    } else if world_y <= 88 && kind_roll < 54 {
        (BLOCK_GOLD_ORE, BLOCK_DEEPSLATE_GOLD_ORE, 2.4)
    } else if (46..=170).contains(&world_y) && kind_roll < 70 {
        (BLOCK_COPPER_ORE, BLOCK_DEEPSLATE_COPPER_ORE, 3.4)
    } else if world_y >= 50 && kind_roll < 86 {
        (BLOCK_COAL_ORE, BLOCK_DEEPSLATE_COAL_ORE, 3.8)
    } else if world_y <= 185 {
        (BLOCK_IRON_ORE, BLOCK_DEEPSLATE_IRON_ORE, 2.8)
    } else {
        return base_rock;
    };

    // Stretch slightly per cell for organic vein shapes instead of rigid spheres.
    let rx = if (h & (1 << 24)) != 0 { 1.3 } else { 0.9 };
    let rz = if (h & (1 << 25)) != 0 { 1.3 } else { 0.9 };
    let dist_sq = (dx * dx) / (rx * rx) + dy * dy + (dz * dz) / (rz * rz);
    if dist_sq <= radius_sq {
        if deepslate { ore_deep } else { ore_stone }
    } else {
        base_rock
    }
}

/// Evaluates base terrain (bedrock, strata, ores, surface, water, caves, and ravines)
/// before trees and the `(0, 0)` showcase tower.
pub(super) fn base_terrain_block(
    world_x: i32,
    world_y: i32,
    world_z: i32,
    col: ColumnSample,
    seed: u32,
) -> u8 {
    if world_y < 0 || world_y >= WORLD_HEIGHT {
        return BLOCK_AIR;
    }

    // Traditional bedrock floor: solid at y = 0, noisy fade up to y = 4.
    if world_y == 0 {
        return BLOCK_BEDROCK;
    }
    if world_y <= BEDROCK_MAX_Y {
        let chance = (BEDROCK_MAX_Y + 1 - world_y) as f32 / (BEDROCK_MAX_Y + 1) as f32;
        if hash3d(world_x, world_y, world_z, seed.wrapping_add(829)) < chance {
            return BLOCK_BEDROCK;
        }
    }

    // Above terrain surface: fill with ocean water below SEA_LEVEL, air above.
    if world_y >= col.height {
        return if world_y < SEA_LEVEL {
            BLOCK_WATER
        } else {
            BLOCK_AIR
        };
    }

    // Ravines carve down through terrain and fill with water anywhere y < SEA_LEVEL.
    if let Some(ravine) = col.ravine {
        if is_ravine_carved(world_x, world_y, world_z, ravine, seed) {
            return if world_y < SEA_LEVEL {
                BLOCK_WATER
            } else {
                BLOCK_AIR
            };
        }
    }

    // Caves carve dry air pockets underground (never water-filled).
    if is_cave_carved(world_x, world_y, world_z, col.height, seed) {
        return BLOCK_AIR;
    }

    // Surface & topsoil layers.
    let depth = col.height - 1 - world_y;
    match col.surface {
        SurfaceKind::Grass => {
            if depth == 0 {
                return BLOCK_GRASS;
            }
            if depth <= col.dirt_depth {
                return BLOCK_DIRT;
            }
        }
        SurfaceKind::BeachSand => {
            if depth <= col.dirt_depth {
                return BLOCK_SAND;
            }
        }
        SurfaceKind::GravelPatch => {
            if depth <= 2 {
                return BLOCK_GRAVEL;
            }
        }
        SurfaceKind::OceanRock => {}
    }

    let deepslate = is_deepslate_layer(world_x, world_y, world_z, seed);
    rock_or_ore(world_x, world_y, world_z, deepslate, seed)
}

