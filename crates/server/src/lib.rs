use glam::Vec3;
use rustc_hash::FxHashSet;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use world::{
    Aabb, BLOCK_AIR, BLOCK_BEDROCK, BLOCKS_JSON_PATH, BlockRegistry, ChunkData, ChunkPos,
    DROP_DEFAULT_PICKUP_DELAY, DropKind, DropPool, DropSnapshot, DropTable, DropUpdate, GameMode,
    ITEMS_JSON_PATH, ItemRegistry, SpawnOutcome, StubPickupReceiver, VoxelSample,
    WORLD_HEIGHT_CHUNKS, World, is_block_solid,
};

const MAX_COLUMNS_PER_TICK: usize = 16;
const UNLOAD_HYSTERESIS: i32 = 2;
const SERVER_TICK_DT: f32 = 0.05; // 20 TPS fixed simulation timestep
const SERVER_TICK_DURATION: Duration = Duration::from_millis(50);
const MAX_CATCHUP_TICKS: usize = 4;

pub enum ClientToServer {
    UpdatePlayerChunk {
        cx: i32,
        cz: i32,
        render_distance: i32,
    },
    /// Authoritative torso center + mode for drop magnet attraction and pickup validation.
    UpdatePlayerPos {
        pos: [f32; 3],
        game_mode: GameMode,
    },
    BreakBlock {
        pos: [i32; 3],
        game_mode: GameMode,
    },
    PlaceBlock {
        pos: [i32; 3],
        block_id: u8,
        player_aabb_min: [f32; 3],
        player_aabb_max: [f32; 3],
        game_mode: GameMode,
    },
    Shutdown,
}

pub enum ServerToClient {
    ChunkLoaded(Box<ChunkData>),
    ColumnLoaded { cx: i32, cz: i32 },
    ChunkUnloaded(ChunkPos),
    BlockChanged { pos: [i32; 3], block_id: u8 },
    DropSpawned(DropSnapshot),
    DropsUpdated(Vec<DropUpdate>),
    DropsRemoved(Vec<u64>),
    DropPickedUp { id: u64, kind: DropKind, count: u16 },
}

pub struct ServerHandle {
    pub tx: Sender<ClientToServer>,
    pub rx: Receiver<ServerToClient>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(ClientToServer::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Spawns the local authoritative server on a dedicated background thread.
pub fn spawn_local_server(seed: u32) -> ServerHandle {
    let (c2s_tx, c2s_rx) = mpsc::channel();
    let (s2c_tx, s2c_rx) = mpsc::channel();

    let handle = thread::Builder::new()
        .name("voxel-server".into())
        .spawn(move || run_server_loop(seed, c2s_rx, s2c_tx))
        .expect("Failed to spawn local server thread");

    ServerHandle {
        tx: c2s_tx,
        rx: s2c_rx,
        thread: Some(handle),
    }
}

struct ServerState {
    registry: BlockRegistry,
    items: ItemRegistry,
    drop_table: DropTable,
    world: World,
    drops: DropPool,
    pickup_receiver: StubPickupReceiver,
    player_chunk: Option<(i32, i32)>,
    player_pos: Option<Vec3>,
    player_game_mode: GameMode,
    render_distance: i32,
    rng_state: u64,
}

impl ServerState {
    /// Fast deterministic splitmix64 step in `[0.0, 1.0)` for drop pop velocities and bob phases.
    fn next_f32(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn spawn_drop_pop(
        &mut self,
        kind: DropKind,
        center: Vec3,
        count: u16,
        tx: &Sender<ServerToClient>,
    ) {
        let vx = (self.next_f32() * 2.0 - 1.0) * 1.4;
        let vy = 2.4 + self.next_f32() * 1.0;
        let vz = (self.next_f32() * 2.0 - 1.0) * 1.4;
        let bob_phase = self.next_f32() * std::f32::consts::TAU;

        match self.drops.spawn(
            kind,
            center,
            Vec3::new(vx, vy, vz),
            count,
            DROP_DEFAULT_PICKUP_DELAY,
            bob_phase,
            &self.items,
        ) {
            SpawnOutcome::Spawned(snap) => {
                let _ = tx.send(ServerToClient::DropSpawned(snap));
            }
            SpawnOutcome::Merged(update) => {
                let _ = tx.send(ServerToClient::DropsUpdated(vec![update]));
            }
        }
    }

    fn tick_drops(&mut self, dt: f32, tx: &Sender<ServerToClient>) {
        if self.drops.is_empty() {
            return;
        }
        let events = self.drops.tick(
            dt,
            &self.world,
            &self.items,
            self.player_pos,
            self.player_game_mode,
            &mut self.pickup_receiver,
        );
        if !events.removed.is_empty() {
            let _ = tx.send(ServerToClient::DropsRemoved(events.removed));
        }
        for picked in events.picked_up {
            let _ = tx.send(ServerToClient::DropPickedUp {
                id: picked.id,
                kind: picked.kind,
                count: picked.count,
            });
        }
        if !events.updated.is_empty() {
            let _ = tx.send(ServerToClient::DropsUpdated(events.updated));
        }
    }

    /// Applies a single `ClientToServer` message; returns `false` on shutdown.
    fn handle_message(&mut self, msg: ClientToServer, tx: &Sender<ServerToClient>) -> bool {
        match msg {
            ClientToServer::UpdatePlayerChunk {
                cx,
                cz,
                render_distance,
            } => {
                self.player_chunk = Some((cx, cz));
                self.render_distance = render_distance.max(1);
                true
            }
            ClientToServer::UpdatePlayerPos { pos, game_mode } => {
                self.player_pos = Some(Vec3::from_array(pos));
                self.player_game_mode = game_mode;
                true
            }
            ClientToServer::BreakBlock { pos, game_mode } => {
                self.handle_break_block(pos, game_mode, tx);
                true
            }
            ClientToServer::PlaceBlock {
                pos,
                block_id,
                player_aabb_min,
                player_aabb_max,
                game_mode,
            } => {
                self.handle_place_block(
                    pos,
                    block_id,
                    player_aabb_min,
                    player_aabb_max,
                    game_mode,
                    tx,
                );
                true
            }
            ClientToServer::Shutdown => false,
        }
    }

    fn handle_break_block(
        &mut self,
        pos: [i32; 3],
        game_mode: GameMode,
        tx: &Sender<ServerToClient>,
    ) {
        if game_mode == GameMode::Spectator {
            return;
        }
        let [wx, wy, wz] = pos;
        let VoxelSample::Loaded(existing) = self.world.sample_block(wx, wy, wz) else {
            return;
        };
        if existing == BLOCK_AIR {
            return;
        }
        if game_mode != GameMode::Creative
            && (existing == BLOCK_BEDROCK || self.registry.get(existing).is_unbreakable())
        {
            return;
        }
        if self.world.set_block(wx, wy, wz, BLOCK_AIR) {
            let _ = tx.send(ServerToClient::BlockChanged {
                pos,
                block_id: BLOCK_AIR,
            });
            self.drops.wake_near_block(wx, wy, wz);

            // Spawn physical drops & XP only in Survival (Creative breaks silently).
            if game_mode == GameMode::Survival {
                let drop = self.drop_table.get(existing);
                let center = Vec3::new(wx as f32 + 0.5, wy as f32 + 0.5, wz as f32 + 0.5);
                if let Some(kind) = drop.kind {
                    if drop.count > 0 {
                        self.spawn_drop_pop(kind, center, drop.count, tx);
                    }
                }
                if drop.xp > 0 {
                    self.spawn_drop_pop(DropKind::Xp, center, drop.xp, tx);
                }
            }
        }
    }

    fn handle_place_block(
        &mut self,
        pos: [i32; 3],
        block_id: u8,
        player_aabb_min: [f32; 3],
        player_aabb_max: [f32; 3],
        game_mode: GameMode,
        tx: &Sender<ServerToClient>,
    ) {
        if game_mode == GameMode::Spectator {
            return;
        }
        if block_id == BLOCK_AIR || !self.registry.get(block_id).defined {
            return;
        }
        let [wx, wy, wz] = pos;
        let VoxelSample::Loaded(existing) = self.world.sample_block(wx, wy, wz) else {
            return;
        };
        // Allow replacing air or non-solid blocks (e.g. water, sugarcane).
        if existing != BLOCK_AIR && is_block_solid(existing) {
            return;
        }

        // WHY: Prevent placing a solid block inside the player's body until the server
        // tracks authoritative player transforms directly.
        if game_mode.has_collision() && is_block_solid(block_id) {
            let block_aabb = Aabb {
                min: Vec3::new(wx as f32, wy as f32, wz as f32),
                max: Vec3::new((wx + 1) as f32, (wy + 1) as f32, (wz + 1) as f32),
            };
            let player_aabb = Aabb {
                min: Vec3::from_array(player_aabb_min),
                max: Vec3::from_array(player_aabb_max),
            };
            if block_aabb.intersects(&player_aabb) {
                return;
            }
        }

        if self.world.set_block(wx, wy, wz, block_id) {
            let _ = tx.send(ServerToClient::BlockChanged { pos, block_id });
            self.drops.wake_near_block(wx, wy, wz);
        }
    }
}

fn run_server_loop(seed: u32, rx: Receiver<ClientToServer>, tx: Sender<ServerToClient>) {
    let registry = BlockRegistry::load_from_file(BLOCKS_JSON_PATH);
    let items = ItemRegistry::load_from_file(ITEMS_JSON_PATH);
    let drop_table = DropTable::build(&registry, &items);

    let mut state = ServerState {
        registry,
        items,
        drop_table,
        world: World::new(),
        drops: DropPool::new(),
        pickup_receiver: StubPickupReceiver::default(),
        player_chunk: None,
        player_pos: None,
        player_game_mode: GameMode::Survival,
        render_distance: 16,
        rng_state: (seed as u64) ^ 0xA076_1D64_78BD_642F,
    };
    let mut loaded_columns: FxHashSet<(i32, i32)> = FxHashSet::default();
    let mut next_tick = Instant::now() + SERVER_TICK_DURATION;

    loop {
        // Block until initial player chunk arrives
        if state.player_chunk.is_none() {
            match rx.recv() {
                Ok(msg) => {
                    if !state.handle_message(msg, &tx) {
                        break;
                    }
                }
                Err(_) => break,
            }
            next_tick = Instant::now() + SERVER_TICK_DURATION;
        }

        // Drain any newer client updates before ticking or generating chunks
        let mut should_exit = false;
        loop {
            match rx.try_recv() {
                Ok(msg) => {
                    if !state.handle_message(msg, &tx) {
                        should_exit = true;
                        break;
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    should_exit = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if should_exit {
            break;
        }

        // Fixed 20 TPS entity simulation (capped to prevent spiral-of-death after heavy worldgen)
        let now = Instant::now();
        let mut catchup = 0;
        while now >= next_tick && catchup < MAX_CATCHUP_TICKS {
            state.tick_drops(SERVER_TICK_DT, &tx);
            next_tick += SERVER_TICK_DURATION;
            catchup += 1;
        }
        if catchup == MAX_CATCHUP_TICKS && now >= next_tick {
            next_tick = now + SERVER_TICK_DURATION;
        }

        let Some((cam_cx, cam_cz)) = state.player_chunk else {
            continue;
        };
        let render_distance = state.render_distance;

        // 1. Unload columns beyond render_distance + hysteresis
        let unload_limit = render_distance + UNLOAD_HYSTERESIS;
        let to_unload: Vec<(i32, i32)> = loaded_columns
            .iter()
            .copied()
            .filter(|&(cx, cz)| {
                (cx - cam_cx).abs() > unload_limit || (cz - cam_cz).abs() > unload_limit
            })
            .collect();

        let mut unloaded_drop_ids = Vec::new();
        for (cx, cz) in to_unload {
            loaded_columns.remove(&(cx, cz));
            for cy in 0..WORLD_HEIGHT_CHUNKS {
                let pos = ChunkPos { x: cx, y: cy, z: cz };
                state.world.unload_chunk(pos);
                unloaded_drop_ids.extend(state.drops.unload_chunk(pos));
                if tx.send(ServerToClient::ChunkUnloaded(pos)).is_err() {
                    return;
                }
            }
        }
        if !unloaded_drop_ids.is_empty()
            && tx
                .send(ServerToClient::DropsRemoved(unloaded_drop_ids))
                .is_err()
        {
            return;
        }

        // 2. Gather missing columns within render_distance, sorted closest-first
        let mut missing = Vec::new();
        for dz in -render_distance..=render_distance {
            for dx in -render_distance..=render_distance {
                let col = (cam_cx + dx, cam_cz + dz);
                if !loaded_columns.contains(&col) {
                    missing.push((col, dx * dx + dz * dz));
                }
            }
        }

        if missing.is_empty() {
            // Sleep until the next 20 TPS tick or an incoming client message
            let wait = next_tick
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(16));
            match rx.recv_timeout(wait) {
                Ok(msg) => {
                    if !state.handle_message(msg, &tx) {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            continue;
        }

        missing.sort_unstable_by_key(|&(_, dist_sq)| dist_sq);
        let batch: Vec<(i32, i32)> = missing
            .into_iter()
            .take(MAX_COLUMNS_PER_TICK)
            .map(|(col, _)| col)
            .collect();

        for &col in &batch {
            loaded_columns.insert(col);
        }

        // 3. Generate the batch in parallel via worldgen (Rayon)
        let generated = worldgen::generate_columns_parallel(&batch, seed);
        for ((cx, cz), chunks) in generated {
            for (pos, maybe_chunk) in chunks {
                if let Some(chunk) = maybe_chunk {
                    state.world.insert_chunk(chunk);
                    if tx
                        .send(ServerToClient::ChunkLoaded(Box::new(chunk)))
                        .is_err()
                    {
                        return;
                    }
                } else {
                    state.world.mark_air_chunk(pos);
                }
            }
            state.world.mark_column_loaded(cx, cz);
            if tx.send(ServerToClient::ColumnLoaded { cx, cz }).is_err() {
                return;
            }
        }
    }
}
