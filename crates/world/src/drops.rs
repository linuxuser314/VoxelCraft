use glam::Vec3;

use crate::{
    BlockRegistry, CHUNK_SIZE, ChunkPos, GameMode, ItemRegistry, VoxelSample, World, is_block_solid,
};

pub const DROP_DESPAWN_SECS: f32 = 300.0; // 5 minutes
pub const DROP_DEFAULT_PICKUP_DELAY: f32 = 0.4;
pub const DROP_THROW_PICKUP_DELAY: f32 = 1.25;
pub const DROP_GRAVITY: f32 = -20.0;
pub const DROP_TERMINAL_VEL: f32 = -30.0;
pub const DROP_HALF_EXTENT: f32 = 0.125; // 0.25^3 world-unit collision box
pub const DROP_DRAG_AIR: f32 = 0.96;
pub const DROP_DRAG_GROUND: f32 = 0.72;
pub const DROP_MAGNET_RADIUS: f32 = 3.5;
pub const DROP_XP_MAGNET_RADIUS: f32 = 5.5;
pub const DROP_PICKUP_RADIUS: f32 = 0.85;
pub const DROP_MERGE_RADIUS: f32 = 1.25;
pub const DROP_SLEEP_SPEED_SQ: f32 = 0.0004;
pub const DROP_BLOCK_MAX_STACK: u16 = 64;
pub const DROP_XP_MAX_VALUE: u16 = 500;
const INITIAL_POOL_CAPACITY: usize = 512;

#[cfg(not(feature = "server"))]
pub type DropChunkMap = rustc_hash::FxHashMap<ChunkPos, Vec<u32>>;
#[cfg(feature = "server")]
pub type DropChunkMap = std::collections::HashMap<ChunkPos, Vec<u32>>;

#[cfg(not(feature = "server"))]
pub type DropIdMap = rustc_hash::FxHashMap<u64, u32>;
#[cfg(feature = "server")]
pub type DropIdMap = std::collections::HashMap<u64, u32>;

/// Unified category for lightweight floating entities (blocks, 2D items, XP orbs).
/// Kept separate from complex mob entities so large piles stay cache-friendly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropKind {
    Block(u8),
    Item(u16),
    /// XP orb; `DroppedEntity.count` stores the XP value so merging shares one code path.
    Xp,
}

#[derive(Clone, Copy, Debug)]
pub struct DroppedEntity {
    pub id: u64,
    pub kind: DropKind,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Stack size for `Block`/`Item`, or XP amount for `Xp`.
    pub count: u16,
    pub age_secs: f32,
    pub pickup_delay: f32,
    pub bob_phase: f32,
    pub on_ground: bool,
    /// When true, voxel collision is skipped until woken by a nearby block edit or player magnet.
    pub sleeping: bool,
    pub chunk: ChunkPos,
}

/// Wire snapshot sent once on spawn so clients can mirror the entity without full-pool resyncs.
#[derive(Clone, Copy, Debug)]
pub struct DropSnapshot {
    pub id: u64,
    pub kind: DropKind,
    pub pos: [f32; 3],
    pub count: u16,
    pub bob_phase: f32,
    pub age_secs: f32,
}

/// Compact delta sent only for awake/merged drops; sleeping drops send zero traffic per tick.
#[derive(Clone, Copy, Debug)]
pub struct DropUpdate {
    pub id: u64,
    pub pos: [f32; 3],
    pub count: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct DropPickupEvent {
    pub id: u64,
    pub kind: DropKind,
    pub count: u16,
}

/// Per-tick diff emitted by `DropPool::tick` for network / client replication.
#[derive(Default, Debug)]
pub struct DropTickEvents {
    pub updated: Vec<DropUpdate>,
    pub removed: Vec<u64>,
    pub picked_up: Vec<DropPickupEvent>,
}

/// Integration hook for player inventory & XP absorption.
/// Returns the leftover count that could NOT be accepted (`0` = fully absorbed).
pub trait PickupReceiver {
    /// Returns `false` when the receiver has no capacity for `kind`, suppressing magnet attraction.
    fn can_accept(&self, kind: DropKind) -> bool;
    fn on_pickup(&mut self, kind: DropKind, count: u16) -> u16;
}

/// Placeholder receiver useful for standalone tests that accept all drops.
// KEEP: Preserved as a lightweight receiver for headless drop-physics tests.
#[derive(Default, Debug)]
pub struct StubPickupReceiver {
    pub total_items_picked: u64,
    pub total_xp_picked: u64,
}

impl PickupReceiver for StubPickupReceiver {
    fn can_accept(&self, _kind: DropKind) -> bool {
        true
    }

    fn on_pickup(&mut self, kind: DropKind, count: u16) -> u16 {
        match kind {
            DropKind::Xp => self.total_xp_picked += count as u64,
            DropKind::Block(_) | DropKind::Item(_) => self.total_items_picked += count as u64,
        }
        0
    }
}

/// Pre-resolved block break drop rule stored in a flat 256-slot table.
#[derive(Clone, Copy, Debug, Default)]
pub struct ResolvedDrop {
    pub kind: Option<DropKind>,
    pub count: u16,
    pub xp: u16,
}

/// O(1) lookup table mapping `block_id -> ResolvedDrop`, built once from `blocks.json` + `items.json`.
pub struct DropTable {
    table: [ResolvedDrop; 256],
}

impl DropTable {
    pub fn build(blocks: &BlockRegistry, items: &ItemRegistry) -> Self {
        let mut table = [ResolvedDrop::default(); 256];

        for def in &blocks.definitions {
            let kind = match def.drop.as_deref() {
                None => Some(DropKind::Block(def.id)),
                Some("none") => None,
                Some(spec) => {
                    if let Some(block_name) = spec.strip_prefix("block:") {
                        let target_id = blocks.id_by_name(block_name).unwrap_or_else(|| {
                            panic!(
                                "Block '{}' references unknown drop block '{}'",
                                def.name, block_name
                            )
                        });
                        Some(DropKind::Block(target_id))
                    } else if let Some(item_name) = spec.strip_prefix("item:") {
                        let item_id = items.id_by_name(item_name).unwrap_or_else(|| {
                            panic!(
                                "Block '{}' references unknown drop item '{}'",
                                def.name, item_name
                            )
                        });
                        Some(DropKind::Item(item_id))
                    } else {
                        panic!(
                            "Block '{}' has invalid drop spec '{}' (expected 'none', 'block:<name>', or 'item:<name>')",
                            def.name, spec
                        );
                    }
                }
            };

            let count = if kind.is_some() {
                def.drop_count.unwrap_or(1).max(1)
            } else {
                0
            };

            table[def.id as usize] = ResolvedDrop {
                kind,
                count,
                xp: def.drop_xp.unwrap_or(0),
            };
        }

        Self { table }
    }

    #[inline(always)]
    pub fn get(&self, block_id: u8) -> ResolvedDrop {
        self.table[block_id as usize]
    }
}

#[inline]
pub fn world_pos_to_chunk(pos: Vec3) -> ChunkPos {
    let cs = CHUNK_SIZE as i32;
    ChunkPos {
        x: (pos.x.floor() as i32).div_euclid(cs),
        y: (pos.y.floor() as i32).div_euclid(cs),
        z: (pos.z.floor() as i32).div_euclid(cs),
    }
}

/// Outcome of `DropPool::spawn`.
#[derive(Clone, Copy, Debug)]
pub enum SpawnOutcome {
    /// Spawned a brand-new entity.
    Spawned(DropSnapshot),
    /// Merged completely into an existing nearby stack.
    Merged(DropUpdate),
}

/// Dense flat pool of dropped entities indexed spatially by 16x16x16 `ChunkPos`.
///
/// WHY: Keeping drops out of `ChunkData` preserves 4 KB cache-tight voxel chunks for meshing,
/// while `by_chunk` gives O(visible chunks) frustum/vertical culling and O(bucket) chunk unloading.
pub struct DropPool {
    entities: Vec<DroppedEntity>,
    by_chunk: DropChunkMap,
    by_id: DropIdMap,
    next_id: u64,
}

impl Default for DropPool {
    fn default() -> Self {
        Self::new()
    }
}

impl DropPool {
    pub fn new() -> Self {
        Self {
            // WHY: Pre-allocating avoids early 2x Vec reallocations during normal mining bursts.
            entities: Vec::with_capacity(INITIAL_POOL_CAPACITY),
            by_chunk: DropChunkMap::default(),
            by_id: DropIdMap::default(),
            next_id: 1,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    // KEEP: Used by Part 2 GPU instanced renderer to iterate all drops or per-chunk visible buckets.
    #[inline]
    pub fn entities(&self) -> &[DroppedEntity] {
        &self.entities
    }

    // KEEP: Used by Part 2 frustum culling to gather only drops inside visible 16x16x16 chunks.
    #[inline]
    pub fn chunk_indices(&self, chunk: ChunkPos) -> Option<&[u32]> {
        self.by_chunk.get(&chunk).map(|v| v.as_slice())
    }

    // KEEP: Used by Part 2 client-side pool mirroring when `ServerToClient::DropSpawned` arrives.
    pub fn insert_snapshot(&mut self, snap: DropSnapshot) {
        if self.by_id.contains_key(&snap.id) {
            return;
        }
        let pos = Vec3::from_array(snap.pos);
        let chunk = world_pos_to_chunk(pos);
        let idx = self.entities.len() as u32;
        self.entities.push(DroppedEntity {
            id: snap.id,
            kind: snap.kind,
            pos,
            vel: Vec3::ZERO,
            count: snap.count,
            age_secs: snap.age_secs,
            pickup_delay: 0.0,
            bob_phase: snap.bob_phase,
            on_ground: false,
            sleeping: false,
            chunk,
        });
        self.by_id.insert(snap.id, idx);
        self.by_chunk.entry(chunk).or_default().push(idx);
    }

    // KEEP: Used by Part 2 client-side pool mirroring when `ServerToClient::DropsUpdated` arrives.
    pub fn apply_update(&mut self, update: DropUpdate) {
        let Some(&idx_u32) = self.by_id.get(&update.id) else {
            return;
        };
        let idx = idx_u32 as usize;
        let new_pos = Vec3::from_array(update.pos);
        let new_chunk = world_pos_to_chunk(new_pos);
        let old_chunk = self.entities[idx].chunk;
        self.entities[idx].pos = new_pos;
        self.entities[idx].count = update.count;
        if new_chunk != old_chunk {
            self.move_entity_chunk(idx, new_chunk);
        }
    }

    /// Spawns a drop, first attempting to merge into a nearby stack of the same `DropKind`.
    pub fn spawn(
        &mut self,
        kind: DropKind,
        pos: Vec3,
        vel: Vec3,
        count: u16,
        pickup_delay: f32,
        bob_phase: f32,
        items: &ItemRegistry,
    ) -> SpawnOutcome {
        let count = count.max(1);
        let max_stack = Self::max_stack_for(kind, items);

        if let Some(target_idx) = self.find_merge_target(None, kind, pos, count, max_stack) {
            let target = &mut self.entities[target_idx];
            target.count += count;
            target.age_secs = target.age_secs.min(DROP_DESPAWN_SECS * 0.5);
            return SpawnOutcome::Merged(DropUpdate {
                id: target.id,
                pos: target.pos.to_array(),
                count: target.count,
            });
        }

        let id = self.next_id;
        self.next_id += 1;
        let chunk = world_pos_to_chunk(pos);
        let idx = self.entities.len() as u32;

        self.entities.push(DroppedEntity {
            id,
            kind,
            pos,
            vel,
            count,
            age_secs: 0.0,
            pickup_delay,
            bob_phase,
            on_ground: false,
            sleeping: false,
            chunk,
        });
        self.by_id.insert(id, idx);
        self.by_chunk.entry(chunk).or_default().push(idx);

        SpawnOutcome::Spawned(DropSnapshot {
            id,
            kind,
            pos: pos.to_array(),
            count,
            bob_phase,
            age_secs: 0.0,
        })
    }

    /// O(1) dense removal via `swap_remove`, keeping `by_chunk` and `by_id` in sync.
    pub fn remove_at(&mut self, idx: usize) -> DroppedEntity {
        let last_idx = self.entities.len() - 1;
        let removed = self.entities.swap_remove(idx);

        self.by_id.remove(&removed.id);
        self.remove_index_from_chunk(removed.chunk, idx as u32);

        if idx < last_idx {
            let moved_id = self.entities[idx].id;
            let moved_chunk = self.entities[idx].chunk;
            self.by_id.insert(moved_id, idx as u32);
            self.replace_index_in_chunk(moved_chunk, last_idx as u32, idx as u32);
        }

        removed
    }

    pub fn remove_by_id(&mut self, id: u64) -> Option<DroppedEntity> {
        let idx = *self.by_id.get(&id)? as usize;
        Some(self.remove_at(idx))
    }

    /// Removes all drops inside an unloaded 16x16x16 chunk and returns their IDs.
    pub fn unload_chunk(&mut self, chunk: ChunkPos) -> Vec<u64> {
        let mut removed_ids = Vec::new();
        while let Some(&idx_u32) = self.by_chunk.get(&chunk).and_then(|b| b.last()) {
            let removed = self.remove_at(idx_u32 as usize);
            removed_ids.push(removed.id);
        }
        removed_ids
    }

    /// Wakes sleeping drops around a modified block so items resting on a broken block fall.
    pub fn wake_near_block(&mut self, wx: i32, wy: i32, wz: i32) {
        let min_p = Vec3::new(wx as f32 - 0.5, wy as f32 - 0.5, wz as f32 - 0.5);
        let max_p = Vec3::new(wx as f32 + 1.5, wy as f32 + 2.0, wz as f32 + 1.5);
        let c_min = world_pos_to_chunk(min_p);
        let c_max = world_pos_to_chunk(max_p);

        for cy in c_min.y..=c_max.y {
            for cz in c_min.z..=c_max.z {
                for cx in c_min.x..=c_max.x {
                    let pos = ChunkPos {
                        x: cx,
                        y: cy,
                        z: cz,
                    };
                    let Some(bucket) = self.by_chunk.get(&pos) else {
                        continue;
                    };
                    for &idx_u32 in bucket {
                        let e = &mut self.entities[idx_u32 as usize];
                        if e.pos.x >= min_p.x
                            && e.pos.x <= max_p.x
                            && e.pos.y >= min_p.y
                            && e.pos.y <= max_p.y
                            && e.pos.z >= min_p.z
                            && e.pos.z <= max_p.z
                        {
                            e.sleeping = false;
                            e.on_ground = false;
                        }
                    }
                }
            }
        }
    }

    /// Advances all drops by `dt` seconds: despawn timer, player attraction/pickup,
    /// gravity/voxel collision, sleeping, and post-settle stack merging.
    pub fn tick(
        &mut self,
        dt: f32,
        world: &World,
        items: &ItemRegistry,
        player_pos: Option<Vec3>,
        player_game_mode: GameMode,
        receiver: &mut impl PickupReceiver,
    ) -> DropTickEvents {
        let mut events = DropTickEvents::default();
        let can_pickup = player_pos.is_some() && player_game_mode != GameMode::Spectator;
        let pickup_r_sq = DROP_PICKUP_RADIUS * DROP_PICKUP_RADIUS;

        let mut i = 0;
        while i < self.entities.len() {
            self.entities[i].age_secs += dt;
            if self.entities[i].pickup_delay > 0.0 {
                self.entities[i].pickup_delay = (self.entities[i].pickup_delay - dt).max(0.0);
            }

            // 1. 5-minute despawn
            if self.entities[i].age_secs >= DROP_DESPAWN_SECS {
                let removed = self.remove_at(i);
                events.removed.push(removed.id);
                continue;
            }

            // 2. Player attraction & pickup
            let mut pulled = false;
            if can_pickup
                && self.entities[i].pickup_delay <= 0.0
                // WHY: Guard magnet + pickup when the player's inventory has no room for this kind
                // so full inventories never drag uncollectible drops around the player.
                && receiver.can_accept(self.entities[i].kind)
            {
                let target = player_pos.unwrap();
                let to_player = target - self.entities[i].pos;
                let dist_sq = to_player.length_squared();

                if dist_sq <= pickup_r_sq {
                    let kind = self.entities[i].kind;
                    let count = self.entities[i].count;
                    let leftover = receiver.on_pickup(kind, count);
                    let taken = count.saturating_sub(leftover);
                    if taken > 0 {
                        if leftover == 0 {
                            let removed = self.remove_at(i);
                            events.picked_up.push(DropPickupEvent {
                                id: removed.id,
                                kind,
                                count: taken,
                            });
                            continue;
                        } else {
                            self.entities[i].count = leftover;
                            events.updated.push(DropUpdate {
                                id: self.entities[i].id,
                                pos: self.entities[i].pos.to_array(),
                                count: leftover,
                            });
                        }
                    }
                } else {
                    let magnet_r = match self.entities[i].kind {
                        DropKind::Xp => DROP_XP_MAGNET_RADIUS,
                        DropKind::Block(_) | DropKind::Item(_) => DROP_MAGNET_RADIUS,
                    };
                    if dist_sq <= magnet_r * magnet_r && dist_sq > 1e-6 {
                        let dist = dist_sq.sqrt();
                        let dir = to_player / dist;
                        let pull_strength = 1.0 - (dist / magnet_r);
                        let speed = 5.5 + pull_strength * 10.0;
                        self.entities[i].vel = dir * speed;
                        self.entities[i].sleeping = false;
                        self.entities[i].on_ground = false;
                        pulled = true;
                    }
                }
            }

            // 3. Skip voxel collision entirely for sleeping drops (zero CPU & zero network traffic)
            if self.entities[i].sleeping {
                i += 1;
                continue;
            }

            // Freeze if the column is unloaded so drops never fall into streaming void.
            let prev_pos = self.entities[i].pos;
            let sample_here = world.sample_block(
                prev_pos.x.floor() as i32,
                prev_pos.y.floor() as i32,
                prev_pos.z.floor() as i32,
            );
            if sample_here == VoxelSample::Unloaded {
                self.entities[i].vel = Vec3::ZERO;
                i += 1;
                continue;
            }

            if !pulled {
                self.entities[i].vel.y =
                    (self.entities[i].vel.y + DROP_GRAVITY * dt).max(DROP_TERMINAL_VEL);
            }

            // If buried inside a newly placed solid block, pop gently upward out of it.
            if let VoxelSample::Loaded(id_here) = sample_here {
                if is_block_solid(id_here) {
                    self.entities[i].pos.y = prev_pos.y.floor() + 1.0 + DROP_HALF_EXTENT;
                    self.entities[i].vel.y = self.entities[i].vel.y.max(1.5);
                }
            }

            // Axis-separated movement (Y, then X, then Z)
            let vel = self.entities[i].vel;
            let mut pos = self.entities[i].pos;
            let mut new_vel = vel;
            let mut on_ground = false;

            // Y axis
            let next_y = pos.y + new_vel.y * dt;
            if new_vel.y <= 0.0 {
                let foot_y = (next_y - DROP_HALF_EXTENT).floor() as i32;
                if is_solid_at(world, pos.x.floor() as i32, foot_y, pos.z.floor() as i32) {
                    pos.y = foot_y as f32 + 1.0 + DROP_HALF_EXTENT;
                    new_vel.y = 0.0;
                    on_ground = true;
                } else {
                    pos.y = next_y;
                }
            } else {
                let head_y = (next_y + DROP_HALF_EXTENT).floor() as i32;
                if is_solid_at(world, pos.x.floor() as i32, head_y, pos.z.floor() as i32) {
                    pos.y = head_y as f32 - DROP_HALF_EXTENT;
                    new_vel.y = 0.0;
                } else {
                    pos.y = next_y;
                }
            }

            // X axis
            let next_x = pos.x + new_vel.x * dt;
            let check_x = if new_vel.x >= 0.0 {
                (next_x + DROP_HALF_EXTENT).floor() as i32
            } else {
                (next_x - DROP_HALF_EXTENT).floor() as i32
            };
            if is_solid_at(world, check_x, pos.y.floor() as i32, pos.z.floor() as i32) {
                new_vel.x = 0.0;
            } else {
                pos.x = next_x;
            }

            // Z axis
            let next_z = pos.z + new_vel.z * dt;
            let check_z = if new_vel.z >= 0.0 {
                (next_z + DROP_HALF_EXTENT).floor() as i32
            } else {
                (next_z - DROP_HALF_EXTENT).floor() as i32
            };
            if is_solid_at(world, pos.x.floor() as i32, pos.y.floor() as i32, check_z) {
                new_vel.z = 0.0;
            } else {
                pos.z = next_z;
            }

            // Drag & sleep check
            if !pulled {
                let drag = if on_ground {
                    DROP_DRAG_GROUND
                } else {
                    DROP_DRAG_AIR
                };
                new_vel.x *= drag;
                new_vel.z *= drag;
            }

            let just_settled =
                on_ground && !pulled && new_vel.length_squared() < DROP_SLEEP_SPEED_SQ;
            if just_settled {
                new_vel = Vec3::ZERO;
            }

            self.entities[i].pos = pos;
            self.entities[i].vel = new_vel;
            self.entities[i].on_ground = on_ground;
            self.entities[i].sleeping = just_settled;

            let new_chunk = world_pos_to_chunk(pos);
            if new_chunk != self.entities[i].chunk {
                self.move_entity_chunk(i, new_chunk);
            }

            // 4. Opportunistic stack merge when settling on the ground
            if just_settled {
                let kind = self.entities[i].kind;
                let count = self.entities[i].count;
                let max_stack = Self::max_stack_for(kind, items);
                if let Some(target_idx) =
                    self.find_merge_target(Some(i), kind, pos, count, max_stack)
                {
                    let donor_age = self.entities[i].age_secs;
                    let target = &mut self.entities[target_idx];
                    target.count += count;
                    target.age_secs = target.age_secs.min(donor_age);
                    let target_update = DropUpdate {
                        id: target.id,
                        pos: target.pos.to_array(),
                        count: target.count,
                    };
                    let removed = self.remove_at(i);
                    events.removed.push(removed.id);
                    events.updated.push(target_update);
                    continue;
                }
            }

            if (pos - prev_pos).length_squared() > 1e-6 || just_settled {
                events.updated.push(DropUpdate {
                    id: self.entities[i].id,
                    pos: pos.to_array(),
                    count: self.entities[i].count,
                });
            }

            i += 1;
        }

        events
    }

    #[inline]
    fn max_stack_for(kind: DropKind, items: &ItemRegistry) -> u16 {
        match kind {
            DropKind::Block(_) => DROP_BLOCK_MAX_STACK,
            DropKind::Item(id) => items.max_stack(id),
            DropKind::Xp => DROP_XP_MAX_VALUE,
        }
    }

    fn find_merge_target(
        &self,
        skip_idx: Option<usize>,
        kind: DropKind,
        pos: Vec3,
        add_count: u16,
        max_stack: u16,
    ) -> Option<usize> {
        let r = Vec3::splat(DROP_MERGE_RADIUS);
        let c_min = world_pos_to_chunk(pos - r);
        let c_max = world_pos_to_chunk(pos + r);
        let r_sq = DROP_MERGE_RADIUS * DROP_MERGE_RADIUS;

        for cy in c_min.y..=c_max.y {
            for cz in c_min.z..=c_max.z {
                for cx in c_min.x..=c_max.x {
                    let chunk = ChunkPos {
                        x: cx,
                        y: cy,
                        z: cz,
                    };
                    let Some(bucket) = self.by_chunk.get(&chunk) else {
                        continue;
                    };
                    for &idx_u32 in bucket {
                        let idx = idx_u32 as usize;
                        if Some(idx) == skip_idx {
                            continue;
                        }
                        let cand = &self.entities[idx];
                        if cand.kind == kind
                            && cand.count.saturating_add(add_count) <= max_stack
                            && cand.pos.distance_squared(pos) <= r_sq
                        {
                            return Some(idx);
                        }
                    }
                }
            }
        }
        None
    }

    fn move_entity_chunk(&mut self, idx: usize, new_chunk: ChunkPos) {
        let old_chunk = self.entities[idx].chunk;
        if old_chunk == new_chunk {
            return;
        }
        self.remove_index_from_chunk(old_chunk, idx as u32);
        self.by_chunk.entry(new_chunk).or_default().push(idx as u32);
        self.entities[idx].chunk = new_chunk;
    }

    fn remove_index_from_chunk(&mut self, chunk: ChunkPos, target_idx: u32) {
        let mut empty = false;
        if let Some(bucket) = self.by_chunk.get_mut(&chunk) {
            if let Some(pos) = bucket.iter().position(|&v| v == target_idx) {
                bucket.swap_remove(pos);
            }
            empty = bucket.is_empty();
        }
        if empty {
            self.by_chunk.remove(&chunk);
        }
    }

    fn replace_index_in_chunk(&mut self, chunk: ChunkPos, old_idx: u32, new_idx: u32) {
        if let Some(bucket) = self.by_chunk.get_mut(&chunk) {
            if let Some(slot) = bucket.iter_mut().find(|v| **v == old_idx) {
                *slot = new_idx;
            }
        }
    }
}

#[inline]
fn is_solid_at(world: &World, wx: i32, wy: i32, wz: i32) -> bool {
    match world.sample_block(wx, wy, wz) {
        VoxelSample::Loaded(id) => is_block_solid(id),
        VoxelSample::Unloaded => true,
    }
}
