use glam::Vec3;

use crate::{
    BLOCK_AIR, BLOCK_BIRCH_SAPLING, BLOCK_CARROT_CROP, BLOCK_OAK_SAPLING, BLOCK_POTATO_CROP,
    BLOCK_SPRUCE_SAPLING, BLOCK_SUGARCANE, BLOCK_WATER, BLOCK_WHEAT_CROP, CHUNK_SIZE, VoxelSample,
    World,
};

const MAX_PHYSICS_SUBSTEP: f32 = 1.0 / 60.0;
const COLLISION_SKIN: f32 = 1e-4;
const COLLISION_SNAP_EPS: f32 = 1e-3;

pub const GRAVITY: f32 = 30.0;
pub const TERMINAL_VELOCITY: f32 = 50.0;
/// Gives a crisp ~1.26-block jump height against `GRAVITY = 30.0`.
pub const JUMP_SPEED: f32 = 8.7;

const WATER_GRAVITY: f32 = 6.0;
const WATER_MAX_SINK: f32 = 4.0;
const WATER_SWIM_UP_SPEED: f32 = 4.6;
const WATER_SHORE_HOP_SPEED: f32 = 7.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
    Spectator,
}

impl GameMode {
    pub const fn cycle(self) -> Self {
        match self {
            GameMode::Survival => GameMode::Creative,
            GameMode::Creative => GameMode::Spectator,
            GameMode::Spectator => GameMode::Survival,
        }
    }

    pub const fn allows_flight(self) -> bool {
        matches!(self, GameMode::Creative | GameMode::Spectator)
    }

    pub const fn has_collision(self) -> bool {
        !matches!(self, GameMode::Spectator)
    }

    pub const fn label(self) -> &'static str {
        match self {
            GameMode::Survival => "Survival",
            GameMode::Creative => "Creative",
            GameMode::Spectator => "Spectator",
        }
    }
}

/// Shared mob archetypes; `Pig` is wired into the specs seam now for iteration 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobKind {
    Player,
    Pig,
}

#[derive(Clone, Copy, Debug)]
pub struct MobSpecs {
    pub half_width: f32,
    pub height: f32,
    pub eye_height: f32,
}

impl MobKind {
    pub const fn specs(self) -> MobSpecs {
        match self {
            MobKind::Player => MobSpecs {
                half_width: 0.3,
                height: 1.8,
                eye_height: 1.62,
            },
            MobKind::Pig => MobSpecs {
                half_width: 0.45,
                height: 0.9,
                eye_height: 0.72,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    /// Builds an AABB anchored at the mob's feet `(x, y, z)` (centered horizontally).
    #[inline]
    pub fn from_feet(feet: Vec3, half_width: f32, height: f32) -> Self {
        Self {
            min: Vec3::new(feet.x - half_width, feet.y, feet.z - half_width),
            max: Vec3::new(feet.x + half_width, feet.y + height, feet.z + half_width),
        }
    }

    #[inline]
    pub fn offset(self, delta: Vec3) -> Self {
        Self {
            min: self.min + delta,
            max: self.max + delta,
        }
    }

    #[inline]
    pub fn intersects(&self, other: &Self) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
            && self.min.z < other.max.z
            && self.max.z > other.min.z
    }

    /// Inclusive integer voxel bounds overlapped by this AABB, inset slightly
    /// so flush face contact does not spuriously include neighboring voxels.
    #[inline]
    pub fn voxel_bounds(&self) -> (i32, i32, i32, i32, i32, i32) {
        (
            (self.min.x + COLLISION_SKIN).floor() as i32,
            (self.max.x - COLLISION_SKIN).floor() as i32,
            (self.min.y + COLLISION_SKIN).floor() as i32,
            (self.max.y - COLLISION_SKIN).floor() as i32,
            (self.min.z + COLLISION_SKIN).floor() as i32,
            (self.max.z - COLLISION_SKIN).floor() as i32,
        )
    }
}

/// Physical body shared by the player mob and AI mobs (e.g. pigs).
#[derive(Clone, Copy, Debug)]
pub struct MobBody {
    pub kind: MobKind,
    /// World-space feet position (centered on X and Z).
    pub pos: Vec3,
    /// World-space velocity in blocks/sec.
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub half_width: f32,
    pub height: f32,
    pub eye_height: f32,
    pub on_ground: bool,
    pub in_water: bool,
    pub flying: bool,
    pub noclip: bool,
}

impl MobBody {
    pub fn new(kind: MobKind, feet_pos: Vec3) -> Self {
        let specs = kind.specs();
        Self {
            kind,
            pos: feet_pos,
            vel: Vec3::ZERO,
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            half_width: specs.half_width,
            height: specs.height,
            eye_height: specs.eye_height,
            on_ground: false,
            in_water: false,
            flying: false,
            noclip: false,
        }
    }

    #[inline]
    pub fn aabb(&self) -> Aabb {
        Aabb::from_feet(self.pos, self.half_width, self.height)
    }

    #[inline]
    pub fn eye_pos(&self) -> Vec3 {
        Vec3::new(self.pos.x, self.pos.y + self.eye_height, self.pos.z)
    }

    #[inline]
    pub fn forward(&self) -> Vec3 {
        Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize()
    }
}

/// Desired movement intent fed into `step_mob_body` by either player input or mob AI.
#[derive(Clone, Copy, Debug, Default)]
pub struct MobMoveInput {
    /// Desired horizontal direction in world XZ (length 0..=1).
    pub wish_dir: Vec3,
    /// Target horizontal speed in blocks/sec.
    pub move_speed: f32,
    /// Vertical throttle in `-1.0..=1.0` (used while flying or in Spectator).
    pub vertical_axis: f32,
    /// Jump on ground or swim upward in water.
    pub jump: bool,
    /// Target vertical speed when flying (blocks/sec).
    pub fly_vertical_speed: f32,
}

#[inline]
pub const fn is_block_solid(block_id: u8) -> bool {
    !matches!(
        block_id,
        BLOCK_AIR
            | BLOCK_WATER
            | BLOCK_SUGARCANE
            | BLOCK_OAK_SAPLING
            | BLOCK_BIRCH_SAPLING
            | BLOCK_SPRUCE_SAPLING
            | BLOCK_WHEAT_CROP
            | BLOCK_CARROT_CROP
            | BLOCK_POTATO_CROP
    )
}

#[inline]
pub const fn is_block_fluid(block_id: u8) -> bool {
    block_id == BLOCK_WATER
}

/// Advances a `MobBody` by `dt` seconds with axis-separated swept AABB collision.
/// Unloaded columns pause gravity for the mob's current footprint and block entry
/// at chunk borders so entities never drop into the void while chunks stream.
pub fn step_mob_body(body: &mut MobBody, input: MobMoveInput, world: &World, dt: f32) {
    if dt <= 0.0 {
        return;
    }

    // Spectator / noclip path: free camera-style motion with zero world collision.
    if body.noclip {
        let dir = Vec3::new(input.wish_dir.x, input.vertical_axis, input.wish_dir.z)
            .normalize_or_zero();
        body.vel = dir * input.move_speed;
        body.pos += body.vel * dt;
        body.on_ground = false;
        body.in_water = false;
        return;
    }

    let mut remaining = dt;
    while remaining > 0.0 {
        let step = remaining.min(MAX_PHYSICS_SUBSTEP);
        remaining -= step;
        step_substep(body, input, world, step);
    }
}

fn step_substep(body: &mut MobBody, input: MobMoveInput, world: &World, dt: f32) {
    // WHY: Pause physics while the column directly under the mob is still streaming
    // so starting in Survival or Creative never drops the entity into unloaded void.
    if !footprint_columns_loaded(world, body.aabb()) {
        body.vel = Vec3::ZERO;
        return;
    }

    body.in_water = is_aabb_in_water(world, body.aabb());

    let wish_xz = Vec3::new(input.wish_dir.x, 0.0, input.wish_dir.z);
    let wish_xz = if wish_xz.length_squared() > 1.0 {
        wish_xz.normalize()
    } else {
        wish_xz
    };

    if body.flying {
        let target_vx = wish_xz.x * input.move_speed;
        let target_vz = wish_xz.z * input.move_speed;
        let target_vy = input.vertical_axis * input.fly_vertical_speed;
        let blend = 1.0 - (-16.0 * dt).exp();

        body.vel.x += (target_vx - body.vel.x) * blend;
        body.vel.z += (target_vz - body.vel.z) * blend;
        body.vel.y += (target_vy - body.vel.y) * blend;
    } else {
        let (speed_scale, accel) = if body.in_water {
            (0.55, 8.0)
        } else if body.on_ground {
            (1.0, 18.0)
        } else {
            (1.0, 6.0)
        };

        let target_vx = wish_xz.x * input.move_speed * speed_scale;
        let target_vz = wish_xz.z * input.move_speed * speed_scale;
        let blend = 1.0 - (-accel * dt).exp();

        body.vel.x += (target_vx - body.vel.x) * blend;
        body.vel.z += (target_vz - body.vel.z) * blend;

        if body.in_water {
            if input.jump {
                let head_in_water = matches!(
                    world.sample_block(
                        body.pos.x.floor() as i32,
                        (body.pos.y + body.eye_height).floor() as i32,
                        body.pos.z.floor() as i32,
                    ),
                    VoxelSample::Loaded(id) if is_block_fluid(id)
                );
                let target_up = if head_in_water {
                    WATER_SWIM_UP_SPEED
                } else {
                    WATER_SHORE_HOP_SPEED
                };
                let v_blend = 1.0 - (-12.0 * dt).exp();
                body.vel.y += (target_up - body.vel.y) * v_blend;
            } else {
                body.vel.y = (body.vel.y - WATER_GRAVITY * dt).max(-WATER_MAX_SINK);
                body.vel.y *= 1.0 - (4.0 * dt).min(0.9);
            }
            body.on_ground = false;
        } else {
            if body.on_ground && input.jump {
                body.vel.y = JUMP_SPEED;
                body.on_ground = false;
            }
            body.vel.y = (body.vel.y - GRAVITY * dt).max(-TERMINAL_VELOCITY);
        }
    }

    // Resolve horizontal axes first so walking across flat floors glides cleanly,
    // then resolve vertical motion to update `on_ground`.
    let hit_x = move_axis(body, world, 0, body.vel.x * dt);
    if hit_x {
        body.vel.x = 0.0;
    }

    let hit_z = move_axis(body, world, 2, body.vel.z * dt);
    if hit_z {
        body.vel.z = 0.0;
    }

    let prev_vy = body.vel.y;
    let hit_y = move_axis(body, world, 1, prev_vy * dt);
    if hit_y {
        if prev_vy < 0.0 {
            body.on_ground = true;
            if body.flying && input.vertical_axis < 0.0 {
                // Clean Creative landing when deliberately descending into the floor.
                body.flying = false;
            }
        }
        body.vel.y = 0.0;
    } else {
        body.on_ground = false;
    }
}

fn footprint_columns_loaded(world: &World, aabb: Aabb) -> bool {
    let min_cx = (aabb.min.x + COLLISION_SKIN)
        .floor()
        .div_euclid(CHUNK_SIZE as f32) as i32;
    let max_cx = (aabb.max.x - COLLISION_SKIN)
        .floor()
        .div_euclid(CHUNK_SIZE as f32) as i32;
    let min_cz = (aabb.min.z + COLLISION_SKIN)
        .floor()
        .div_euclid(CHUNK_SIZE as f32) as i32;
    let max_cz = (aabb.max.z - COLLISION_SKIN)
        .floor()
        .div_euclid(CHUNK_SIZE as f32) as i32;

    for cz in min_cz..=max_cz {
        for cx in min_cx..=max_cx {
            if !world.is_column_loaded(cx, cz) {
                return false;
            }
        }
    }
    true
}

fn is_aabb_in_water(world: &World, aabb: Aabb) -> bool {
    let (x0, x1, y0, y1, z0, z1) = aabb.voxel_bounds();
    for wy in y0..=y1 {
        for wz in z0..=z1 {
            for wx in x0..=x1 {
                if let VoxelSample::Loaded(id) = world.sample_block(wx, wy, wz) {
                    if is_block_fluid(id) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[inline]
fn voxel_blocks_motion(world: &World, wx: i32, wy: i32, wz: i32) -> bool {
    match world.sample_block(wx, wy, wz) {
        VoxelSample::Loaded(id) => is_block_solid(id),
        // WHY: Treat unloaded border columns as solid walls so entities cannot clip
        // into ungenerated terrain before it streams in.
        VoxelSample::Unloaded => true,
    }
}

/// Sweeps `body` along a single axis (`0 = X`, `1 = Y`, `2 = Z`) by `delta`,
/// clamping strictly outside any solid voxel and returning `true` on contact.
fn move_axis(body: &mut MobBody, world: &World, axis: usize, delta: f32) -> bool {
    if delta == 0.0 {
        return false;
    }

    let aabb = body.aabb();
    let (mut x0, mut x1, mut y0, mut y1, mut z0, mut z1) = aabb.voxel_bounds();

    let (lead_min, lead_max) = match axis {
        0 => (aabb.min.x, aabb.max.x),
        1 => (aabb.min.y, aabb.max.y),
        _ => (aabb.min.z, aabb.max.z),
    };

    let (sweep_lo, sweep_hi) = if delta > 0.0 {
        (
            (lead_max - COLLISION_SKIN).floor() as i32,
            (lead_max + delta).floor() as i32,
        )
    } else {
        (
            (lead_min + delta).floor() as i32,
            (lead_min + COLLISION_SKIN).floor() as i32,
        )
    };

    match axis {
        0 => {
            x0 = sweep_lo;
            x1 = sweep_hi;
        }
        1 => {
            y0 = sweep_lo;
            y1 = sweep_hi;
        }
        _ => {
            z0 = sweep_lo;
            z1 = sweep_hi;
        }
    }

    let mut resolved = delta;
    let mut hit = false;

    for wy in y0..=y1 {
        for wz in z0..=z1 {
            for wx in x0..=x1 {
                if !voxel_blocks_motion(world, wx, wy, wz) {
                    continue;
                }

                let voxel_coord = match axis {
                    0 => wx,
                    1 => wy,
                    _ => wz,
                };

                if delta > 0.0 {
                    let block_min = voxel_coord as f32;
                    if block_min >= lead_max - COLLISION_SNAP_EPS {
                        let allowed = (block_min - COLLISION_SKIN - lead_max).max(0.0);
                        if allowed < resolved {
                            resolved = allowed;
                            hit = true;
                        }
                    }
                } else {
                    let block_max = (voxel_coord + 1) as f32;
                    if block_max <= lead_min + COLLISION_SNAP_EPS {
                        let allowed = (block_max + COLLISION_SKIN - lead_min).min(0.0);
                        if allowed > resolved {
                            resolved = allowed;
                            hit = true;
                        }
                    }
                }
            }
        }
    }

    match axis {
        0 => body.pos.x += resolved,
        1 => body.pos.y += resolved,
        _ => body.pos.z += resolved,
    }
    hit
}
