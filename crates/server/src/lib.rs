use glam::Vec3;
use rustc_hash::FxHashSet;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use world::{
    Aabb, BLOCK_AIR, BLOCK_BEDROCK, BLOCKS_JSON_PATH, BlockRegistry, ChunkData, ChunkPos,
    GameMode, VoxelSample, WORLD_HEIGHT_CHUNKS, World, is_block_solid,
};

const MAX_COLUMNS_PER_TICK: usize = 16;
const UNLOAD_HYSTERESIS: i32 = 2;

pub enum ClientToServer {
    UpdatePlayerChunk {
        cx: i32,
        cz: i32,
        render_distance: i32,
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
    world: World,
    player_chunk: Option<(i32, i32)>,
    render_distance: i32,
}

impl ServerState {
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
        }
    }
}

fn run_server_loop(seed: u32, rx: Receiver<ClientToServer>, tx: Sender<ServerToClient>) {
    let mut state = ServerState {
        registry: BlockRegistry::load_from_file(BLOCKS_JSON_PATH),
        world: World::new(),
        player_chunk: None,
        render_distance: 16,
    };
    let mut loaded_columns: FxHashSet<(i32, i32)> = FxHashSet::default();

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
        }

        // Drain any newer client updates before generating the next batch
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

        for (cx, cz) in to_unload {
            loaded_columns.remove(&(cx, cz));
            for cy in 0..WORLD_HEIGHT_CHUNKS {
                let pos = ChunkPos { x: cx, y: cy, z: cz };
                state.world.unload_chunk(pos);
                if tx.send(ServerToClient::ChunkUnloaded(pos)).is_err() {
                    return;
                }
            }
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
            // Idle cleanly until the player moves, edits a block, or shuts down
            match rx.recv_timeout(Duration::from_millis(16)) {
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
