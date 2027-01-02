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
    /// Accumulated downward fall distance (blocks) since last grounded/water/flying state.
    pub fall_distance: f32,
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
            fall_distance: 0.0,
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
        let dir =
            Vec3::new(input.wish_dir.x, input.vertical_axis, input.wish_dir.z).normalize_or_zero();
        body.vel = dir * input.move_speed;
        body.pos += body.vel * dt;
        body.on_ground = false;
        body.in_water = false;
        body.fall_distance = 0.0;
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

    let prev_y = body.pos.y;
    let prev_vy = body.vel.y;
    let hit_y = move_axis(body, world, 1, prev_vy * dt);
    if body.flying || body.in_water {
        body.fall_distance = 0.0;
    } else if body.pos.y < prev_y {
        // WHY: Accumulate actual swept descent so landing frames preserve full fall height.
        body.fall_distance += prev_y - body.pos.y;
    }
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
                if let VoxelSample::Loaded(id) = world.sample_block(wx, wy, wz)
                    && is_block_fluid(id)
                {
                    return true;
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

pub const PIG_MAX_HEALTH: u8 = 10;
const PIG_WALK_SPEED: f32 = 1.8;
const PIG_TURN_RATE: f32 = 3.5;

/// Network snapshot sent when a mob spawns or enters view.
#[derive(Clone, Copy, Debug)]
pub struct MobSnapshot {
    pub id: u64,
    pub kind: MobKind,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub walking: bool,
    pub health: u8,
    pub max_health: u8,
}

/// Compact per-tick update for an active mob.
#[derive(Clone, Copy, Debug)]
pub struct MobUpdate {
    pub id: u64,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub walking: bool,
    pub health: u8,
}

/// Server-authoritative AI mob entity backed by `MobBody`.
#[derive(Clone, Copy, Debug)]
pub struct MobEntity {
    pub id: u64,
    pub body: MobBody,
    pub health: u8,
    pub max_health: u8,
    pub walking: bool,
    target_yaw: f32,
    state_timer: f32,
}

impl MobEntity {
    #[inline]
    pub fn snapshot(&self) -> MobSnapshot {
        MobSnapshot {
            id: self.id,
            kind: self.body.kind,
            pos: self.body.pos.to_array(),
            yaw: self.body.yaw,
            walking: self.walking,
            health: self.health,
            max_health: self.max_health,
        }
    }

    #[inline]
    pub fn update(&self) -> MobUpdate {
        MobUpdate {
            id: self.id,
            pos: self.body.pos.to_array(),
            yaw: self.body.yaw,
            walking: self.walking,
            health: self.health,
        }
    }
}

/// Pool of passive AI mobs simulated on the server using `step_mob_body`.
pub struct MobPool {
    entities: Vec<MobEntity>,
    next_id: u64,
    rng_state: u64,
}

impl Default for MobPool {
    fn default() -> Self {
        Self::new(0x5049_4753_5F52_4E47)
    }
}

impl MobPool {
    pub fn new(seed: u64) -> Self {
        Self {
            entities: Vec::new(),
            next_id: 1,
            rng_state: seed,
        }
    }

    #[inline]
    pub fn entities(&self) -> &[MobEntity] {
        &self.entities
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    fn next_f32(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 40) as f32) / ((1u32 << 24) as f32)
    }

    /// Spawns a pig at world-space feet coordinates and returns its initial snapshot.
    pub fn spawn_pig(&mut self, feet_pos: Vec3) -> MobSnapshot {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let mut body = MobBody::new(MobKind::Pig, feet_pos);
        let yaw = self.next_f32() * std::f32::consts::TAU;
        body.yaw = yaw;
        let entity = MobEntity {
            id,
            body,
            health: PIG_MAX_HEALTH,
            max_health: PIG_MAX_HEALTH,
            walking: false,
            target_yaw: yaw,
            state_timer: 0.5 + self.next_f32() * 2.5,
        };
        self.entities.push(entity);
        entity.snapshot()
    }

    /// Applies damage and knockback to a mob by ID. Returns `None` if the mob does not exist.
    pub fn damage_mob(&mut self, id: u64, amount: u8, knockback: Vec3) -> Option<HitMobOutcome> {
        let idx = self.entities.iter().position(|e| e.id == id)?;
        let e = &mut self.entities[idx];
        e.health = e.health.saturating_sub(amount);
        e.body.vel += knockback;
        e.body.on_ground = false;
        if e.health == 0 {
            let dead = self.entities.swap_remove(idx);
            Some(HitMobOutcome::Killed {
                id: dead.id,
                kind: dead.body.kind,
                pos: dead.body.pos,
            })
        } else {
            Some(HitMobOutcome::Damaged(e.update()))
        }
    }

    /// Removes all mobs located inside the unloaded chunk column `(pos.x, pos.z)` and vertical slice `pos.y`.
    pub fn unload_chunk(&mut self, pos: crate::ChunkPos) -> Vec<u64> {
        let mut removed = Vec::new();
        let mut i = 0;
        while i < self.entities.len() {
            let p = self.entities[i].body.pos;
            let cx = (p.x / CHUNK_SIZE as f32).floor() as i32;
            let cy = (p.y / CHUNK_SIZE as f32).floor() as i32;
            let cz = (p.z / CHUNK_SIZE as f32).floor() as i32;
            if cx == pos.x && cy == pos.y && cz == pos.z {
                removed.push(self.entities[i].id);
                self.entities.swap_remove(i);
            } else {
                i += 1;
            }
        }
        removed
    }

    /// Advances all mobs by `dt` seconds with simple turn-then-walk random wander AI.
    pub fn tick(&mut self, dt: f32, world: &World) -> Vec<MobUpdate> {
        let mut updates = Vec::with_capacity(self.entities.len());
        let len = self.entities.len();
        for i in 0..len {
            let mut next_yaw = None;
            let mut next_duration = None;

            {
                let e = &mut self.entities[i];
                e.state_timer -= dt;
                if e.state_timer <= 0.0 {
                    e.walking = !e.walking;
                    if e.walking {
                        next_yaw = Some(0.0);
                        next_duration = Some(0.0);
                    } else {
                        next_duration = Some(0.0);
                    }
                }
            }

            // Pick randomized angle/duration outside the entity borrow.
            if next_yaw.is_some() {
                let yaw = self.next_f32() * std::f32::consts::TAU;
                let dur = 1.5 + self.next_f32() * 3.0;
                let e = &mut self.entities[i];
                e.target_yaw = yaw;
                e.state_timer = dur;
            } else if next_duration.is_some() {
                let dur = 1.0 + self.next_f32() * 2.5;
                self.entities[i].state_timer = dur;
            }

            let e = &mut self.entities[i];
            let mut wish_dir = Vec3::ZERO;
            let mut jump = false;

            if e.walking {
                // Smoothly rotate toward the chosen wander heading before moving forward.
                let diff = wrap_angle_pi(e.target_yaw - e.body.yaw);
                let max_step = PIG_TURN_RATE * dt;
                e.body.yaw += diff.clamp(-max_step, max_step);

                let fwd = Vec3::new(e.body.yaw.cos(), 0.0, e.body.yaw.sin());
                wish_dir = fwd;

                // Hop over 1-block ledges directly ahead.
                let probe = e.body.pos + fwd * (e.body.half_width + 0.35);
                let px = probe.x.floor() as i32;
                let py = e.body.pos.y.floor() as i32;
                let pz = probe.z.floor() as i32;
                let blocked_feet = matches!(
                    world.sample_block(px, py, pz),
                    VoxelSample::Loaded(id) if is_block_solid(id)
                );
                let clear_head = matches!(
                    world.sample_block(px, py + 1, pz),
                    VoxelSample::Loaded(id) if !is_block_solid(id)
                );
                if blocked_feet && clear_head && e.body.on_ground {
                    jump = true;
                }
            }

            let input = MobMoveInput {
                wish_dir,
                move_speed: PIG_WALK_SPEED,
                vertical_axis: 0.0,
                jump,
                fly_vertical_speed: 0.0,
            };
            step_mob_body(&mut e.body, input, world, dt);
            if e.body.on_ground && e.body.fall_distance > 0.0 {
                let fall = e.body.fall_distance;
                e.body.fall_distance = 0.0;
                if fall > 3.0 {
                    let dmg = (fall - 3.0).ceil() as u8;
                    e.health = e.health.saturating_sub(dmg);
                }
            }
            updates.push(e.update());
        }
        updates
    }
}

/// Outcome of applying damage to a mob in `MobPool`.
#[derive(Clone, Copy, Debug)]
pub enum HitMobOutcome {
    Damaged(MobUpdate),
    Killed { id: u64, kind: MobKind, pos: Vec3 },
}

#[inline]
fn wrap_angle_pi(mut angle: f32) -> f32 {
    while angle > std::f32::consts::PI {
        angle -= std::f32::consts::TAU;
    }
    while angle < -std::f32::consts::PI {
        angle += std::f32::consts::TAU;
    }
    angle
}
