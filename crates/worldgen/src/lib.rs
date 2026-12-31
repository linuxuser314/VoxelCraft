use rayon::prelude::*;
use world::{
    BLOCK_BRICK, BLOCK_DIRT, BLOCK_GLASS, BLOCK_GRASS, BLOCK_LEAVES, BLOCK_OAK_LOG, BLOCK_STONE,
    BLOCK_WATER, BLOCK_WOOD, CHUNK_SIZE, ChunkData, ChunkPos, WORLD_HEIGHT_CHUNKS,
};

pub type GeneratedColumn = ((i32, i32), Vec<(ChunkPos, Option<ChunkData>)>);

const TOWER_BASE_Y: i32 = 32;
/// Manual showcase stack placed at local `(0, z = 0)` from `y = 32` upwards in every column.
const TOWER_BLOCKS: [u8; 9] = [
    BLOCK_STONE,
    BLOCK_GRASS,
    BLOCK_DIRT,
    BLOCK_WOOD,
    BLOCK_BRICK,
    BLOCK_OAK_LOG,
    BLOCK_LEAVES,
    BLOCK_GLASS,
    BLOCK_WATER,
];

// Fast deterministic integer hash for 2D grid coordinates (no allocations)
#[inline]
fn hash2d(x: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h as f32) / (u32::MAX as f32)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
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

    let nx0 = lerp(n00, n10, xf);
    let nx1 = lerp(n01, n11, xf);
    lerp(nx0, nx1, zf)
}

/// Returns terrain height in world voxel units using 4-octave fBm.
/// Taller rolling hills spanning roughly y = 4..=52.
pub fn terrain_height(world_x: i32, world_z: i32, seed: u32) -> i32 {
    let mut amplitude = 1.0;
    let mut frequency = 0.02;
    let mut sum = 0.0;
    let mut norm = 0.0;

    for octave in 0..4 {
        let n = value_noise_2d(
            world_x as f32 * frequency,
            world_z as f32 * frequency,
            seed.wrapping_add(octave * 1013),
        );
        sum += n * amplitude;
        norm += amplitude;
        amplitude *= 0.5;
        frequency *= 2.0;
    }

    let h = sum / norm; // [0.0, 1.0]
    (4.0 + h * 48.0).round() as i32
}

/// Generates a single 16x16x16 chunk at any (x, y, z) chunk coordinate.
/// Returns `None` if the entire chunk is air above the terrain.
pub fn generate_stone_chunk(pos: ChunkPos, seed: u32) -> Option<ChunkData> {
    let mut chunk = ChunkData::new(pos);
    let base_x = pos.x * CHUNK_SIZE as i32;
    let base_y = pos.y * CHUNK_SIZE as i32;
    let base_z = pos.z * CHUNK_SIZE as i32;
    let mut has_solid = false;

    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let height = terrain_height(base_x + x as i32, base_z + z as i32, seed);
            for y in 0..CHUNK_SIZE {
                if base_y + (y as i32) < height {
                    chunk.set(x, y, z, BLOCK_STONE);
                    has_solid = true;
                }
            }
        }
    }

    if has_solid { Some(chunk) } else { None }
}

/// Generates an entire vertical column of chunks, computing the 16x16 heightmap once.
/// Also places a manual 1x1 block showcase tower starting at `y = 32` at local `(0, z = 0)`.
pub fn generate_column(cx: i32, cz: i32, seed: u32) -> Vec<(ChunkPos, Option<ChunkData>)> {
    let base_x = cx * CHUNK_SIZE as i32;
    let base_z = cz * CHUNK_SIZE as i32;

    let mut heights = [0i32; CHUNK_SIZE * CHUNK_SIZE];
    let mut max_height = i32::MIN;
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let h = terrain_height(base_x + x as i32, base_z + z as i32, seed);
            heights[z * CHUNK_SIZE + x] = h;
            if h > max_height {
                max_height = h;
            }
        }
    }

    // WHY: Include the showcase tower top so upper chunks above low terrain aren't skipped as air.
    let tower_top = TOWER_BASE_Y + TOWER_BLOCKS.len() as i32;
    let column_top = max_height.max(tower_top);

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
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let height = heights[z * CHUNK_SIZE + x];
                let local_top = (height - base_y).clamp(0, CHUNK_SIZE as i32) as usize;
                if local_top > 0 {
                    has_solid = true;
                    for y in 0..local_top {
                        chunk.set(x, y, z, BLOCK_STONE);
                    }
                }
            }
        }

        // Manual 1x1 block tower starting at y = 32 upwards at local (0, z = 0)
        for (idx, &block_id) in TOWER_BLOCKS.iter().enumerate() {
            let world_y = TOWER_BASE_Y + idx as i32;
            if world_y >= base_y && world_y < base_y + CHUNK_SIZE as i32 {
                chunk.set(0, (world_y - base_y) as usize, 0, block_id);
                has_solid = true;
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

