use bytemuck::{Pod, Zeroable};

pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;
pub const AIR_CHUNK: u32 = u32::MAX;

/// Compile-time selectable hasher:
/// - Default (client / single-player): fast FxHashMap
/// - `--features server`: DoS-resistant SipHash HashMap
#[cfg(not(feature = "server"))]
pub type ChunkMap = rustc_hash::FxHashMap<ChunkPos, u32>;

#[cfg(feature = "server")]
pub type ChunkMap = std::collections::HashMap<ChunkPos, u32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct ChunkPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug)]
#[repr(C, align(64))]
pub struct ChunkData {
    pub pos: ChunkPos,
    pub blocks: [u8; CHUNK_VOLUME],
}

impl ChunkData {
    pub fn new(pos: ChunkPos) -> Self {
        Self {
            pos,
            blocks: [0; CHUNK_VOLUME],
        }
    }

    #[inline(always)]
    pub fn index(x: usize, y: usize, z: usize) -> usize {
        (y << 8) | (z << 4) | x
    }

    #[inline(always)]
    pub fn get(&self, x: usize, y: usize, z: usize) -> u8 {
        self.blocks[Self::index(x, y, z)]
    }

    #[inline(always)]
    pub fn set(&mut self, x: usize, y: usize, z: usize, block_id: u8) {
        self.blocks[Self::index(x, y, z)] = block_id;
    }
}

pub struct World {
    /// Dense, contiguous pool of non-air chunks (zero holes, zero Option wrappers).
    pub chunks: Vec<ChunkData>,
    /// Translates chunk coordinates -> index in `chunks`, or `AIR_CHUNK`.
    pub chunk_map: ChunkMap,
}

impl World {
    pub fn new() -> Self {
        Self {
            chunks: Vec::new(),
            chunk_map: ChunkMap::default(),
        }
    }

    pub fn insert_chunk(&mut self, data: ChunkData) {
        let pos = data.pos;
        if let Some(&existing) = self.chunk_map.get(&pos) {
            if existing != AIR_CHUNK {
                self.chunks[existing as usize] = data;
                return;
            }
        }
        let idx = self.chunks.len() as u32;
        self.chunks.push(data);
        self.chunk_map.insert(pos, idx);
    }

    pub fn mark_air_chunk(&mut self, pos: ChunkPos) {
        if let Some(&existing) = self.chunk_map.get(&pos) {
            if existing != AIR_CHUNK {
                self.remove_chunk_data(existing as usize);
            }
        }
        self.chunk_map.insert(pos, AIR_CHUNK);
    }

    /// O(1) dense removal using `swap_remove`.
    pub fn unload_chunk(&mut self, pos: ChunkPos) {
        if let Some(idx) = self.chunk_map.remove(&pos) {
            if idx != AIR_CHUNK {
                self.remove_chunk_data(idx as usize);
            }
        }
    }

    fn remove_chunk_data(&mut self, idx: usize) {
        self.chunks.swap_remove(idx);
        if idx < self.chunks.len() {
            let moved_pos = self.chunks[idx].pos;
            self.chunk_map.insert(moved_pos, idx as u32);
        }
    }

    /// Builds a fun 16x16x16 test pattern with stone, dirt/grass, wood, and brick.
    pub fn build_test_chunk(&mut self) {
        let mut chunk = ChunkData::new(ChunkPos { x: 0, y: 0, z: 0 });

        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    // Base floor + checkered stone/brick + stepped pyramid + wooden pillars
                    let is_floor = y == 0;
                    let is_platform = y == 1 && (x + z) % 2 == 0;
                    let is_pillar = (x == 2 || x == 13) && (z == 2 || z == 13) && y < 7;
                    let is_arch = y == 7 && (x >= 2 && x <= 13) && (z == 2 || z == 13);
                    let is_center_step = (x >= 5 && x <= 10) && (z >= 5 && z <= 10) && y == 2;
                    let is_center_top = (x >= 7 && x <= 8) && (z >= 7 && z <= 8) && y == 3;

                    if is_pillar || is_arch {
                        chunk.set(x, y, z, 3); // Wood
                    } else if is_center_top {
                        chunk.set(x, y, z, 4); // Brick
                    } else if is_center_step {
                        chunk.set(x, y, z, 2); // Grass/Dirt
                    } else if is_platform {
                        chunk.set(x, y, z, 4); // Brick
                    } else if is_floor {
                        chunk.set(x, y, z, if (x + z) % 2 == 0 { 1 } else { 2 });
                    }
                }
            }
        }

        self.insert_chunk(chunk);
        // Example of marking the sky chunk directly above as loaded air (0 bytes in `chunks`)
        self.mark_air_chunk(ChunkPos { x: 0, y: 1, z: 0 });
    }
}

/// Packed vertex layout (8 bytes total):
/// - `data`:
///     bits  0..5 : local x (0..=16)
///     bits  5..10: local y (0..=16)
///     bits 10..15: local z (0..=16)
///     bits 15..18: face_dir (0:+X, 1:-X, 2:+Y, 3:-Y, 4:+Z, 5:-Z)
///     bits 18..20: corner uv index (0..3)
/// - `tile`: atlas tile index (0..3)
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PackedVertex {
    pub data: u32,
    pub tile: u32,
}

impl PackedVertex {
    pub fn pack(x: u32, y: u32, z: u32, face: u32, uv_idx: u32, tile: u32) -> Self {
        let data = (x & 0x1F)
            | ((y & 0x1F) << 5)
            | ((z & 0x1F) << 10)
            | ((face & 0x7) << 15)
            | ((uv_idx & 0x3) << 18);
        Self { data, tile }
    }
}

/// Simple neighbor-culled face mesher for a single chunk.
pub fn mesh_chunk(chunk: &ChunkData) -> (Vec<PackedVertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // (dx, dy, dz, face_id, 4 corners in CCW order)
    const FACES: [(i32, i32, i32, u32, [[u32; 3]; 4]); 6] = [
        // +X
        (1, 0, 0, 0, [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]]),
        // -X
        (-1, 0, 0, 1, [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]]),
        // +Y (top)
        (0, 1, 0, 2, [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]]),
        // -Y (bottom)
        (0, -1, 0, 3, [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]),
        // +Z
        (0, 0, 1, 4, [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]]),
        // -Z
        (0, 0, -1, 5, [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]]),
    ];

    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if block == 0 {
                    continue;
                }
                let tile = (block - 1) as u32;

                for &(dx, dy, dz, face_id, corners) in &FACES {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    let nz = z as i32 + dz;

                    let is_air = if nx < 0
                        || ny < 0
                        || nz < 0
                        || nx >= CHUNK_SIZE as i32
                        || ny >= CHUNK_SIZE as i32
                        || nz >= CHUNK_SIZE as i32
                    {
                        true
                    } else {
                        chunk.get(nx as usize, ny as usize, nz as usize) == 0
                    };

                    if is_air {
                        let base = vertices.len() as u32;
                        for (uv_idx, c) in corners.iter().enumerate() {
                            vertices.push(PackedVertex::pack(
                                x as u32 + c[0],
                                y as u32 + c[1],
                                z as u32 + c[2],
                                face_id,
                                uv_idx as u32,
                                tile,
                            ));
                        }
                        indices.extend_from_slice(&[
                            base,
                            base + 1,
                            base + 2,
                            base,
                            base + 2,
                            base + 3,
                        ]);
                    }
                }
            }
        }
    }

    (vertices, indices)
}

// Fast deterministic integer hash for 2D grid coordinates (no allocations)
#[inline]
fn hash2d(x: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    // Map [0, u32::MAX] -> [0.0, 1.0]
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
pub fn terrain_height(world_x: i32, world_z: i32, seed: u32) -> i32 {
    let mut amplitude = 1.0;
    let mut frequency = 0.04;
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
    // Keep height neatly inside our 16-high chunk for now (range: 2..=14)
    (2.0 + h * 12.0).round() as i32
}

pub fn generate_stone_chunk(pos: ChunkPos, seed: u32) -> ChunkData {
    let mut chunk = ChunkData::new(pos);
    let base_x = pos.x * CHUNK_SIZE as i32;
    let base_z = pos.z * CHUNK_SIZE as i32;

    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let world_x = base_x + x as i32;
            let world_z = base_z + z as i32;
            let height = terrain_height(world_x, world_z, seed).clamp(1, CHUNK_SIZE as i32);

            for y in 0..height as usize {
                chunk.set(x, y, z, 1); // 1 = stone
            }
        }
    }
    chunk
}