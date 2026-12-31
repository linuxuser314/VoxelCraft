pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;
pub const WORLD_HEIGHT_CHUNKS: i32 = 4; // 4 * 16 = 64 blocks tall
pub const AIR_CHUNK: u32 = u32::MAX;

pub const BLOCK_AIR: u8 = 0;
pub const BLOCK_STONE: u8 = 1;
pub const BLOCK_GRASS_DIRT: u8 = 2;
pub const BLOCK_WOOD: u8 = 3;
pub const BLOCK_BRICK: u8 = 4;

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
            blocks: [BLOCK_AIR; CHUNK_VOLUME],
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

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        Self {
            chunks: Vec::new(),
            chunk_map: ChunkMap::default(),
        }
    }

    pub fn get_chunk(&self, pos: ChunkPos) -> Option<&ChunkData> {
        let &idx = self.chunk_map.get(&pos)?;
        if idx == AIR_CHUNK {
            None
        } else {
            self.chunks.get(idx as usize)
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
}
