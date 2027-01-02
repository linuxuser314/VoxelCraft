use world::{
    BLOCK_BIRCH_LEAVES, BLOCK_BIRCH_LOG, BLOCK_OAK_LEAVES, BLOCK_OAK_LOG, BLOCK_SPRUCE_LEAVES,
    BLOCK_SPRUCE_LOG,
};

use super::noise::{fbm_2d, hash2d_u32, lerp, smoothstep, u32_to_f32};
use super::terrain::{SurfaceKind, sample_column};
use super::{SEA_LEVEL, WORLD_HEIGHT};

/// Horizontal spacing of the deterministic tree grid.
pub(super) const TREE_CELL: i32 = 6;
/// Max canopy reach beyond a tree's NW anchor `(ax, az)` (2x2 spruce trunk + radius-3 crown).
pub(super) const TREE_HALO_NEG: i32 = 5;
pub(super) const TREE_HALO_POS: i32 = 4;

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
pub(super) struct TreeInstance {
    kind: TreeKind,
    ax: i32,
    base_y: i32,
    az: i32,
    trunk_h: i32,
    pub(super) min_x: i32,
    pub(super) max_x: i32,
    pub(super) min_y: i32,
    pub(super) max_y: i32,
    pub(super) min_z: i32,
    pub(super) max_z: i32,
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
    pub(super) fn is_log(block_id: u8) -> bool {
        matches!(block_id, BLOCK_OAK_LOG | BLOCK_BIRCH_LOG | BLOCK_SPRUCE_LOG)
    }

    /// Returns `Some(block_id)` if `(world_x, world_y, world_z)` belongs to this tree.
    pub(super) fn sample(&self, world_x: i32, world_y: i32, world_z: i32) -> Option<u8> {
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

pub(super) fn tree_in_cell(gx: i32, gz: i32, seed: u32) -> Option<TreeInstance> {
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
    if col00.height < SEA_LEVEL + 1 || col00.surface != SurfaceKind::Grass || col00.ravine.is_some()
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
        Some(TreeInstance::new(
            TreeKind::Spruce2x2,
            ax,
            min_h,
            az,
            trunk_h,
        ))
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
