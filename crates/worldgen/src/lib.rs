use rayon::prelude::*;
use world::{
    BLOCK_AIR, BLOCK_BEDROCK, BLOCK_BIRCH_LEAVES, BLOCK_BIRCH_LOG, BLOCK_COAL_ORE,
    BLOCK_COPPER_ORE, BLOCK_DEEPSLATE, BLOCK_DEEPSLATE_COAL_ORE, BLOCK_DEEPSLATE_COPPER_ORE,
    BLOCK_DEEPSLATE_DIAMOND_ORE, BLOCK_DEEPSLATE_EMERALD_ORE, BLOCK_DEEPSLATE_GOLD_ORE,
    BLOCK_DEEPSLATE_IRON_ORE, BLOCK_DEEPSLATE_LAPIS_ORE, BLOCK_DEEPSLATE_REDSTONE_ORE,
    BLOCK_DIAMOND_ORE, BLOCK_DIRT, BLOCK_EMERALD_ORE, BLOCK_GOLD_ORE, BLOCK_GRASS, BLOCK_GRAVEL,
    BLOCK_IRON_ORE, BLOCK_LAPIS_ORE, BLOCK_OAK_LEAVES, BLOCK_OAK_LOG, BLOCK_REDSTONE_ORE,
    BLOCK_SAND, BLOCK_SPRUCE_LEAVES, BLOCK_SPRUCE_LOG, BLOCK_STONE, BLOCK_WATER, CHUNK_SIZE,
    ChunkData, ChunkPos, WORLD_HEIGHT_CHUNKS,
};

pub type GeneratedColumn = ((i32, i32), Vec<(ChunkPos, Option<ChunkData>)>);

pub const SEA_LEVEL: i32 = 128;
pub const WORLD_HEIGHT: i32 = WORLD_HEIGHT_CHUNKS * CHUNK_SIZE as i32;

const BEDROCK_MAX_Y: i32 = 4;
const DEEPSLATE_MIN_BLEND_Y: i32 = 60;
const DEEPSLATE_MAX_BLEND_Y: i32 = 68;

/// Horizontal spacing of the deterministic tree grid.
const TREE_CELL: i32 = 6;
/// Max canopy reach beyond a tree's NW anchor `(ax, az)` (2x2 spruce trunk + radius-3 crown).
const TREE_HALO_NEG: i32 = 5;
const TREE_HALO_POS: i32 = 4;

/// 1 block + 2 air blocks = stride of 3.
const TOWER_STRIDE: i32 = 3;
/// Showcase stack IDs matching `assets/blocks.json` (1..=41), placed only at `(0, 0)`.
const TOWER_BLOCKS: [u8; 41] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41,
];

// -----------------------------------------------------------------------------
// Fast deterministic integer hashes & value / ridged noise (zero allocations)
// -----------------------------------------------------------------------------

#[inline(always)]
fn hash2d_u32(x: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline(always)]
fn hash3d_u32(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(2_246_822_519)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline(always)]
fn u32_to_f32(h: u32) -> f32 {
    (h as f32) * (1.0 / u32::MAX as f32)
}

#[inline(always)]
fn hash2d(x: i32, z: i32, seed: u32) -> f32 {
    u32_to_f32(hash2d_u32(x, z, seed))
}

#[inline(always)]
fn hash3d(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    u32_to_f32(hash3d_u32(x, y, z, seed))
}

#[inline(always)]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline(always)]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
}

#[inline(always)]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn value_noise_2d(x: f32, z: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let zi = z.floor() as i32;
    let xf = fade(x - xi as f32);
    let zf = fade(z - zi as f32);

    let n00 = hash2d(xi, zi, seed);
    let n10 = hash2d(xi + 1, zi, seed);
    let n01 = hash2d(xi, zi + 1, seed);
    let n11 = hash2d(xi + 1, zi + 1, seed);

    lerp(lerp(n00, n10, xf), lerp(n01, n11, xf), zf)
}

fn value_noise_3d(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let zi = z.floor() as i32;
    let xf = fade(x - xi as f32);
    let yf = fade(y - yi as f32);
    let zf = fade(z - zi as f32);

    let c000 = hash3d(xi, yi, zi, seed);
    let c100 = hash3d(xi + 1, yi, zi, seed);
    let c010 = hash3d(xi, yi + 1, zi, seed);
    let c110 = hash3d(xi + 1, yi + 1, zi, seed);
    let c001 = hash3d(xi, yi, zi + 1, seed);
    let c101 = hash3d(xi + 1, yi, zi + 1, seed);
    let c011 = hash3d(xi, yi + 1, zi + 1, seed);
    let c111 = hash3d(xi + 1, yi + 1, zi + 1, seed);

    let x00 = lerp(c000, c100, xf);
    let x10 = lerp(c010, c110, xf);
    let x01 = lerp(c001, c101, xf);
    let x11 = lerp(c011, c111, xf);

    let y0 = lerp(x00, x10, yf);
    let y1 = lerp(x01, x11, yf);
    lerp(y0, y1, zf)
}

fn fbm_2d(x: i32, z: i32, base_freq: f32, octaves: u32, seed: u32) -> f32 {
    let mut amp = 1.0;
    let mut freq = base_freq;
    let mut sum = 0.0;
    let mut norm = 0.0;

    for octave in 0..octaves {
        sum += value_noise_2d(
            x as f32 * freq,
            z as f32 * freq,
            seed.wrapping_add(octave.wrapping_mul(1013)),
        ) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }

    sum / norm
}

fn ridged_2d(x: i32, z: i32, base_freq: f32, octaves: u32, seed: u32) -> f32 {
    let mut amp = 1.0;
    let mut freq = base_freq;
    let mut sum = 0.0;
    let mut norm = 0.0;

    for octave in 0..octaves {
        let n = value_noise_2d(
            x as f32 * freq,
            z as f32 * freq,
            seed.wrapping_add(octave.wrapping_mul(1597)),
        );
        let r = 1.0 - (2.0 * n - 1.0).abs();
        sum += (r * r) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }

    sum / norm
}

// -----------------------------------------------------------------------------
// Terrain height, surface material, ravines, caves, strata & ore veins
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SurfaceKind {
    Grass,
    BeachSand,
    GravelPatch,
    OceanRock,
}

#[derive(Clone, Copy, Debug)]
struct RavineColumn {
    path: f32,
    half_width: f32,
    floor_y: i32,
}

#[derive(Clone, Copy, Debug)]
struct ColumnSample {
    height: i32,
    surface: SurfaceKind,
    dirt_depth: i32,
    ravine: Option<RavineColumn>,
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

fn sample_column(world_x: i32, world_z: i32, seed: u32) -> ColumnSample {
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
fn base_terrain_block(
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

// -----------------------------------------------------------------------------
// Halo-evaluated borderless trees (Oak, Birch, 1x1 Spruce, 2x2 Giant Spruce)
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeKind {
    Oak,
    Birch,
    Spruce1x1,
    Spruce2x2,
}

#[derive(Clone, Copy, Debug)]
struct TreeInstance {
    kind: TreeKind,
    ax: i32,
    base_y: i32,
    az: i32,
    trunk_h: i32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
    min_z: i32,
    max_z: i32,
}

impl TreeInstance {
    fn new(kind: TreeKind, ax: i32, base_y: i32, az: i32, trunk_h: i32) -> Self {
        let (neg_r, pos_r, top_extra) = match kind {
            TreeKind::Oak | TreeKind::Birch => (2, 2, 2),
            TreeKind::Spruce1x1 => (2, 2, 2),
            TreeKind::Spruce2x2 => (3, 4, 3),
        };
        Self {
            kind,
            ax,
            base_y,
            az,
            trunk_h,
            min_x: ax - neg_r,
            max_x: ax + pos_r,
            min_y: base_y,
            max_y: (base_y + trunk_h + top_extra).min(WORLD_HEIGHT - 1),
            min_z: az - neg_r,
            max_z: az + pos_r,
        }
    }

    #[inline]
    fn is_log(block_id: u8) -> bool {
        matches!(
            block_id,
            BLOCK_OAK_LOG | BLOCK_BIRCH_LOG | BLOCK_SPRUCE_LOG
        )
    }

    /// Returns `Some(block_id)` if `(world_x, world_y, world_z)` belongs to this tree.
    fn sample(&self, world_x: i32, world_y: i32, world_z: i32) -> Option<u8> {
        if world_x < self.min_x
            || world_x > self.max_x
            || world_y < self.min_y
            || world_y > self.max_y
            || world_z < self.min_z
            || world_z > self.max_z
        {
            return None;
        }

        let dy = world_y - self.base_y;
        match self.kind {
            TreeKind::Oak | TreeKind::Birch => {
                let (log, leaves) = if self.kind == TreeKind::Oak {
                    (BLOCK_OAK_LOG, BLOCK_OAK_LEAVES)
                } else {
                    (BLOCK_BIRCH_LOG, BLOCK_BIRCH_LEAVES)
                };
                let dx = (world_x - self.ax).abs();
                let dz = (world_z - self.az).abs();

                if dx == 0 && dz == 0 && dy < self.trunk_h {
                    return Some(log);
                }

                let top_dy = dy - (self.trunk_h - 2);
                match top_dy {
                    0 | 1 if dx <= 2 && dz <= 2 && !(dx == 2 && dz == 2) => Some(leaves),
                    2 if dx <= 1 && dz <= 1 => Some(leaves),
                    3 if dx + dz <= 1 => Some(leaves),
                    _ => None,
                }
            }
            TreeKind::Spruce1x1 => {
                let dx = (world_x - self.ax).abs();
                let dz = (world_z - self.az).abs();

                if dx == 0 && dz == 0 && dy < self.trunk_h {
                    return Some(BLOCK_SPRUCE_LOG);
                }

                let dist_from_top = (self.trunk_h + 1) - dy;
                if dist_from_top < 0 || dy < 2 {
                    return None;
                }
                let radius = match dist_from_top {
                    0 => 0,
                    1 => 1,
                    2 => 0,
                    3 | 4 => 2,
                    5 => 1,
                    _ if dy >= 3 => 2,
                    _ => return None,
                };
                if dx <= radius && dz <= radius && !(radius == 2 && dx == 2 && dz == 2) {
                    Some(BLOCK_SPRUCE_LEAVES)
                } else {
                    None
                }
            }
            TreeKind::Spruce2x2 => {
                let rx = world_x - self.ax;
                let rz = world_z - self.az;

                if (0..=1).contains(&rx) && (0..=1).contains(&rz) && dy < self.trunk_h {
                    return Some(BLOCK_SPRUCE_LOG);
                }

                let dist_from_top = (self.trunk_h + 2) - dy;
                if dist_from_top < 0 || dy < 4 {
                    return None;
                }

                // Distance from the 2x2 trunk core `[0..=1] x [0..=1]`.
                let ex = if rx < 0 {
                    -rx
                } else if rx > 1 {
                    rx - 1
                } else {
                    0
                };
                let ez = if rz < 0 {
                    -rz
                } else if rz > 1 {
                    rz - 1
                } else {
                    0
                };

                let radius = match dist_from_top {
                    0 => 0,
                    1 => 1,
                    2 => 0,
                    3 => 1,
                    4 => 2,
                    5 => 1,
                    6 => 2,
                    7 => 3,
                    8 => 2,
                    9 => 3,
                    _ if dist_from_top % 2 == 0 => 2,
                    _ => 3,
                };

                if ex <= radius && ez <= radius && (ex + ez) <= radius + 1 {
                    Some(BLOCK_SPRUCE_LEAVES)
                } else {
                    None
                }
            }
        }
    }
}

fn tree_in_cell(gx: i32, gz: i32, seed: u32) -> Option<TreeInstance> {
    let h = hash2d_u32(gx, gz, seed.wrapping_add(1103));
    let ax = gx * TREE_CELL + 1 + ((h & 3) as i32);
    let az = gz * TREE_CELL + 1 + (((h >> 2) & 3) as i32);

    // Keep the (0, 0) showcase tower area clear of tree canopies.
    if ax.abs() <= 5 && az.abs() <= 5 {
        return None;
    }

    // Forest density noise yields open meadows, scattered trees, and dense woods.
    let density = fbm_2d(ax, az, 0.006, 2, seed.wrapping_add(1151));
    let spawn_prob = lerp(0.05, 0.58, smoothstep(0.32, 0.72, density));
    let roll = u32_to_f32(h.rotate_right(8));
    if roll >= spawn_prob {
        return None;
    }

    let col00 = sample_column(ax, az, seed);
    if col00.height < SEA_LEVEL + 1
        || col00.surface != SurfaceKind::Grass
        || col00.ravine.is_some()
    {
        return None;
    }

    // Mix species regionally with per-tree variation so oak, birch, and 1x1 + 2x2 spruce blend naturally.
    let forest_temp = fbm_2d(ax, az, 0.0035, 2, seed.wrapping_add(1217));
    let species_roll = ((h >> 16) % 100) as u32;
    let kind = if forest_temp < 0.44 {
        // Cooler spruce-heavy mix
        if species_roll < 26 {
            TreeKind::Spruce2x2
        } else if species_roll < 78 {
            TreeKind::Spruce1x1
        } else if species_roll < 90 {
            TreeKind::Birch
        } else {
            TreeKind::Oak
        }
    } else if forest_temp > 0.60 {
        // Brighter birch/oak mix
        if species_roll < 48 {
            TreeKind::Birch
        } else if species_roll < 88 {
            TreeKind::Oak
        } else {
            TreeKind::Spruce1x1
        }
    } else {
        // Classic mixed woodland
        if species_roll < 40 {
            TreeKind::Oak
        } else if species_roll < 68 {
            TreeKind::Birch
        } else if species_roll < 88 {
            TreeKind::Spruce1x1
        } else {
            TreeKind::Spruce2x2
        }
    };

    if kind == TreeKind::Spruce2x2 {
        let col10 = sample_column(ax + 1, az, seed);
        let col01 = sample_column(ax, az + 1, seed);
        let col11 = sample_column(ax + 1, az + 1, seed);
        let all_grass = col10.surface == SurfaceKind::Grass
            && col01.surface == SurfaceKind::Grass
            && col11.surface == SurfaceKind::Grass
            && col10.ravine.is_none()
            && col01.ravine.is_none()
            && col11.ravine.is_none();
        let min_h = col00
            .height
            .min(col10.height)
            .min(col01.height)
            .min(col11.height);
        let max_h = col00
            .height
            .max(col10.height)
            .max(col01.height)
            .max(col11.height);
        if !all_grass || min_h < SEA_LEVEL + 1 || (max_h - min_h) > 1 {
            return None;
        }
        let trunk_h = 14 + (((h >> 24) % 6) as i32); // 14..=19
        Some(TreeInstance::new(TreeKind::Spruce2x2, ax, min_h, az, trunk_h))
    } else {
        let trunk_h = match kind {
            TreeKind::Oak => 4 + (((h >> 24) % 3) as i32),
            TreeKind::Birch => 5 + (((h >> 24) % 3) as i32),
            TreeKind::Spruce1x1 => 7 + (((h >> 24) % 4) as i32),
            TreeKind::Spruce2x2 => unreachable!(),
        };
        Some(TreeInstance::new(kind, ax, col00.height, az, trunk_h))
    }
}

#[inline]
fn showcase_tower_base_y(seed: u32) -> i32 {
    let max_base = WORLD_HEIGHT - 1 - ((TOWER_BLOCKS.len() as i32 - 1) * TOWER_STRIDE);
    (terrain_height(0, 0, seed).max(SEA_LEVEL) + 2).min(max_base)
}

/// Pure stateless coordinate query `block_at(x, y, z, seed)`.
/// Evaluates terrain, strata, ores, caves, ravines, haloed borderless trees,
/// and the `(0, 0)` showcase tower with zero cross-chunk state.
pub fn block_at(world_x: i32, world_y: i32, world_z: i32, seed: u32) -> u8 {
    if world_y < 0 || world_y >= WORLD_HEIGHT {
        return BLOCK_AIR;
    }

    if world_x == 0 && world_z == 0 {
        let tower_base = showcase_tower_base_y(seed);
        if world_y >= tower_base {
            let rel = world_y - tower_base;
            if rel % TOWER_STRIDE == 0 {
                let idx = (rel / TOWER_STRIDE) as usize;
                if idx < TOWER_BLOCKS.len() {
                    return TOWER_BLOCKS[idx];
                }
            }
            return BLOCK_AIR;
        }
    }

    let col = sample_column(world_x, world_z, seed);
    let base = base_terrain_block(world_x, world_y, world_z, col, seed);
    if base != BLOCK_AIR {
        return base;
    }

    // Check neighboring tree cells within the canopy halo.
    let min_gx = (world_x - TREE_HALO_POS).div_euclid(TREE_CELL);
    let max_gx = (world_x + TREE_HALO_NEG).div_euclid(TREE_CELL);
    let min_gz = (world_z - TREE_HALO_POS).div_euclid(TREE_CELL);
    let max_gz = (world_z + TREE_HALO_NEG).div_euclid(TREE_CELL);

    let mut leaf_hit: Option<u8> = None;
    for gz in min_gz..=max_gz {
        for gx in min_gx..=max_gx {
            if let Some(tree) = tree_in_cell(gx, gz, seed) {
                if let Some(tb) = tree.sample(world_x, world_y, world_z) {
                    if TreeInstance::is_log(tb) {
                        return tb;
                    }
                    leaf_hit = Some(tb);
                }
            }
        }
    }

    leaf_hit.unwrap_or(BLOCK_AIR)
}

/// Generates an entire vertical column of chunks `(cx, 0..WORLD_HEIGHT_CHUNKS, cz)`.
/// Caches the 16x16 surface/ravine columns and halo tree list once per column for speed,
/// producing identical results to `block_at`.
pub fn generate_column(cx: i32, cz: i32, seed: u32) -> Vec<(ChunkPos, Option<ChunkData>)> {
    let base_x = cx * CHUNK_SIZE as i32;
    let base_z = cz * CHUNK_SIZE as i32;

    let mut cols = [ColumnSample {
        height: 0,
        surface: SurfaceKind::OceanRock,
        dirt_depth: 3,
        ravine: None,
    }; CHUNK_SIZE * CHUNK_SIZE];

    let mut column_top = SEA_LEVEL;
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let sample = sample_column(base_x + x as i32, base_z + z as i32, seed);
            cols[z * CHUNK_SIZE + x] = sample;
            if sample.height > column_top {
                column_top = sample.height;
            }
        }
    }

    // Collect all trees in the column + halo whose canopy or trunk overlaps this column.
    let min_gx = (base_x - TREE_HALO_POS).div_euclid(TREE_CELL);
    let max_gx = (base_x + CHUNK_SIZE as i32 - 1 + TREE_HALO_NEG).div_euclid(TREE_CELL);
    let min_gz = (base_z - TREE_HALO_POS).div_euclid(TREE_CELL);
    let max_gz = (base_z + CHUNK_SIZE as i32 - 1 + TREE_HALO_NEG).div_euclid(TREE_CELL);

    let mut trees = Vec::new();
    for gz in min_gz..=max_gz {
        for gx in min_gx..=max_gx {
            if let Some(tree) = tree_in_cell(gx, gz, seed) {
                if tree.max_x >= base_x
                    && tree.min_x < base_x + CHUNK_SIZE as i32
                    && tree.max_z >= base_z
                    && tree.min_z < base_z + CHUNK_SIZE as i32
                {
                    if tree.max_y + 1 > column_top {
                        column_top = tree.max_y + 1;
                    }
                    trees.push(tree);
                }
            }
        }
    }

    let has_tower = cx == 0 && cz == 0;
    let tower_base = if has_tower {
        let base = showcase_tower_base_y(seed);
        let tower_top = base + ((TOWER_BLOCKS.len() as i32 - 1) * TOWER_STRIDE) + 1;
        if tower_top > column_top {
            column_top = tower_top;
        }
        base
    } else {
        0
    };

    let mut out = Vec::with_capacity(WORLD_HEIGHT_CHUNKS as usize);
    for cy in 0..WORLD_HEIGHT_CHUNKS {
        let pos = ChunkPos { x: cx, y: cy, z: cz };
        let base_y = cy * CHUNK_SIZE as i32;
        if column_top <= base_y {
            out.push((pos, None));
            continue;
        }

        let mut chunk = ChunkData::new(pos);
        let mut has_solid = false;

        // 1. Base terrain, strata, ores, caves, ravines, and water.
        for z in 0..CHUNK_SIZE {
            let wz = base_z + z as i32;
            for x in 0..CHUNK_SIZE {
                let wx = base_x + x as i32;
                let col = cols[z * CHUNK_SIZE + x];
                let fill_top = col.height.max(SEA_LEVEL);
                let local_top = (fill_top - base_y).clamp(0, CHUNK_SIZE as i32) as usize;
                for y in 0..local_top {
                    let wy = base_y + y as i32;
                    let block = base_terrain_block(wx, wy, wz, col, seed);
                    if block != BLOCK_AIR {
                        chunk.set(x, y, z, block);
                        has_solid = true;
                    }
                }
            }
        }

        // 2. Stamp halo-collected trees (logs overwrite leaves/air; leaves only replace air).
        for tree in &trees {
            if tree.max_y < base_y || tree.min_y >= base_y + CHUNK_SIZE as i32 {
                continue;
            }
            let x0 = tree.min_x.max(base_x);
            let x1 = tree.max_x.min(base_x + CHUNK_SIZE as i32 - 1);
            let y0 = tree.min_y.max(base_y);
            let y1 = tree.max_y.min(base_y + CHUNK_SIZE as i32 - 1);
            let z0 = tree.min_z.max(base_z);
            let z1 = tree.max_z.min(base_z + CHUNK_SIZE as i32 - 1);

            for wy in y0..=y1 {
                let ly = (wy - base_y) as usize;
                for wz in z0..=z1 {
                    let lz = (wz - base_z) as usize;
                    for wx in x0..=x1 {
                        if let Some(tb) = tree.sample(wx, wy, wz) {
                            let lx = (wx - base_x) as usize;
                            let existing = chunk.get(lx, ly, lz);
                            if existing == BLOCK_AIR
                                || (TreeInstance::is_log(tb) && !TreeInstance::is_log(existing))
                            {
                                chunk.set(lx, ly, lz, tb);
                                has_solid = true;
                            }
                        }
                    }
                }
            }
        }

        // 3. Showcase tower at world (0, y, 0) in column (0, 0) only, 2 air blocks between each block.
        if has_tower && base_y + CHUNK_SIZE as i32 > tower_base {
            for y in 0..CHUNK_SIZE {
                let wy = base_y + y as i32;
                if wy < tower_base {
                    continue;
                }
                let rel = wy - tower_base;
                let block = if rel % TOWER_STRIDE == 0 {
                    let idx = (rel / TOWER_STRIDE) as usize;
                    if idx < TOWER_BLOCKS.len() {
                        TOWER_BLOCKS[idx]
                    } else {
                        BLOCK_AIR
                    }
                } else {
                    BLOCK_AIR
                };
                chunk.set(0, y, 0, block);
                if block != BLOCK_AIR {
                    has_solid = true;
                }
            }
        }

        out.push((pos, if has_solid { Some(chunk) } else { None }));
    }

    out
}

/// Generates a batch of `(cx, cz)` chunk columns in parallel across Rayon's thread pool.
pub fn generate_columns_parallel(columns: &[(i32, i32)], seed: u32) -> Vec<GeneratedColumn> {
    columns
        .par_iter()
        .map(|&(cx, cz)| ((cx, cz), generate_column(cx, cz, seed)))
        .collect()
}

