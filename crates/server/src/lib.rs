use rustc_hash::FxHashSet;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use world::{ChunkData, ChunkPos, WORLD_HEIGHT_CHUNKS, World};

const MAX_COLUMNS_PER_TICK: usize = 16;
const UNLOAD_HYSTERESIS: i32 = 2;

pub enum ClientToServer {
    UpdatePlayerChunk {
        cx: i32,
        cz: i32,
        render_distance: i32,
    },
    Shutdown,
}

pub enum ServerToClient {
    ChunkLoaded(Box<ChunkData>),
    ColumnLoaded { cx: i32, cz: i32 },
    ChunkUnloaded(ChunkPos),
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

fn run_server_loop(seed: u32, rx: Receiver<ClientToServer>, tx: Sender<ServerToClient>) {
    let mut world = World::new();
    let mut loaded_columns: FxHashSet<(i32, i32)> = FxHashSet::default();
    let mut player_chunk: Option<(i32, i32)> = None;
    let mut render_distance: i32 = 16;

    loop {
        // Block until initial player chunk arrives
        if player_chunk.is_none() {
            match rx.recv() {
                Ok(ClientToServer::UpdatePlayerChunk {
                    cx,
                    cz,
                    render_distance: rd,
                }) => {
                    player_chunk = Some((cx, cz));
                    render_distance = rd.max(1);
                }
                Ok(ClientToServer::Shutdown) | Err(_) => break,
            }
        }

        // Drain any newer client updates before generating the next batch
        let mut should_exit = false;
        loop {
            match rx.try_recv() {
                Ok(ClientToServer::UpdatePlayerChunk {
                    cx,
                    cz,
                    render_distance: rd,
                }) => {
                    player_chunk = Some((cx, cz));
                    render_distance = rd.max(1);
                }
                Ok(ClientToServer::Shutdown) | Err(TryRecvError::Disconnected) => {
                    should_exit = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if should_exit {
            break;
        }

        let Some((cam_cx, cam_cz)) = player_chunk else {
            continue;
        };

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
                world.unload_chunk(pos);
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
            // Idle cleanly until the player moves or shuts down
            match rx.recv_timeout(Duration::from_millis(16)) {
                Ok(ClientToServer::UpdatePlayerChunk {
                    cx,
                    cz,
                    render_distance: rd,
                }) => {
                    player_chunk = Some((cx, cz));
                    render_distance = rd.max(1);
                }
                Ok(ClientToServer::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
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
                    world.insert_chunk(chunk);
                    if tx
                        .send(ServerToClient::ChunkLoaded(Box::new(chunk)))
                        .is_err()
                    {
                        return;
                    }
                } else {
                    world.mark_air_chunk(pos);
                }
            }
            world.mark_column_loaded(cx, cz);
            if tx.send(ServerToClient::ColumnLoaded { cx, cz }).is_err() {
                return;
            }
        }
    }
}
