mod noise;
mod terrain;
mod trees;

// KEEP: Re-export terrain_height so worldgen::terrain_height callers stay intact.
pub use terrain::terrain_height;

use rayon::prelude::*;
use world::{BLOCK_AIR, CHUNK_SIZE, ChunkData, ChunkPos, WORLD_HEIGHT_CHUNKS};

use terrain::{ColumnSample, SurfaceKind, base_terrain_block, sample_column};
use trees::{TREE_CELL, TREE_HALO_NEG, TREE_HALO_POS, TreeInstance, tree_in_cell};

pub type GeneratedColumn = ((i32, i32), Vec<(ChunkPos, Option<ChunkData>)>);

pub const SEA_LEVEL: i32 = 128;
pub const WORLD_HEIGHT: i32 = WORLD_HEIGHT_CHUNKS * CHUNK_SIZE as i32;

pub(crate) const BEDROCK_MAX_Y: i32 = 4;

/// 1 block + 2 air blocks = stride of 3.
const TOWER_STRIDE: i32 = 3;
/// Showcase stack IDs matching `assets/blocks.json` (1..=41), placed only at `(0, 0)`.
const TOWER_BLOCKS: [u8; 41] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41,
];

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
        let pos = ChunkPos {
            x: cx,
            y: cy,
            z: cz,
        };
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
