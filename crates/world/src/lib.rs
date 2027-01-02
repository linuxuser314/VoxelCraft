pub mod blocks;
pub mod cold_pools;
pub mod container;
pub mod crafting;
pub mod defs;
pub mod drops;
pub mod generated_rom;
pub mod inventory;
pub mod items;
pub mod mob;
pub mod rom;

pub use blocks::*;
pub use cold_pools::*;
pub use container::*;
pub use crafting::*;
pub use defs::*;
pub use drops::*;
pub use generated_rom::*;
pub use inventory::*;
pub use items::*;
pub use mob::*;
pub use rom::*;

pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE;
pub const WORLD_HEIGHT_CHUNKS: i32 = 16; // 16 * 16 = 256 blocks tall
pub const AIR_CHUNK: u32 = u32::MAX;

/// Compile-time selectable hasher:
/// - Default (client / single-player): fast FxHashMap / FxHashSet
/// - `--features server`: DoS-resistant SipHash HashMap / HashSet
#[cfg(not(feature = "server"))]
pub type ChunkMap = rustc_hash::FxHashMap<ChunkPos, u32>;

#[cfg(feature = "server")]
pub type ChunkMap = std::collections::HashMap<ChunkPos, u32>;

#[cfg(not(feature = "server"))]
pub type ColumnSet = rustc_hash::FxHashSet<(i32, i32)>;

#[cfg(feature = "server")]
pub type ColumnSet = std::collections::HashSet<(i32, i32)>;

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

/// Result of querying a world-space voxel for collision/physics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoxelSample {
    /// Column is loaded; holds the block ID (`BLOCK_AIR` for empty/air chunks).
    Loaded(u8),
    /// Column has not finished streaming yet.
    Unloaded,
}

pub struct World {
    /// Dense, contiguous pool of non-air chunks (zero holes, zero Option wrappers).
    pub chunks: Vec<ChunkData>,
    /// Translates chunk coordinates -> index in `chunks`, or `AIR_CHUNK`.
    pub chunk_map: ChunkMap,
    /// Columns whose non-air chunks have all been ingested (so missing Y chunks are known air).
    loaded_columns: ColumnSet,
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
            loaded_columns: ColumnSet::default(),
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
        if let Some(&existing) = self.chunk_map.get(&pos)
            && existing != AIR_CHUNK
        {
            self.chunks[existing as usize] = data;
            return;
        }
        let idx = self.chunks.len() as u32;
        self.chunks.push(data);
        self.chunk_map.insert(pos, idx);
    }

    pub fn mark_air_chunk(&mut self, pos: ChunkPos) {
        if let Some(&existing) = self.chunk_map.get(&pos)
            && existing != AIR_CHUNK
        {
            self.remove_chunk_data(existing as usize);
        }
        self.chunk_map.insert(pos, AIR_CHUNK);
    }

    #[inline]
    pub fn mark_column_loaded(&mut self, cx: i32, cz: i32) {
        self.loaded_columns.insert((cx, cz));
    }

    #[inline]
    pub fn is_column_loaded(&self, cx: i32, cz: i32) -> bool {
        self.loaded_columns.contains(&(cx, cz))
    }

    /// Queries the voxel at integer world coordinates, distinguishing loaded air
    /// from not-yet-streamed columns so mobs never fall into unloaded void.
    #[inline]
    pub fn sample_block(&self, wx: i32, wy: i32, wz: i32) -> VoxelSample {
        let world_height = WORLD_HEIGHT_CHUNKS * CHUNK_SIZE as i32;
        if wy < 0 || wy >= world_height {
            return VoxelSample::Loaded(BLOCK_AIR);
        }

        let cx = wx.div_euclid(CHUNK_SIZE as i32);
        let cz = wz.div_euclid(CHUNK_SIZE as i32);
        if !self.is_column_loaded(cx, cz) {
            return VoxelSample::Unloaded;
        }

        let cy = wy.div_euclid(CHUNK_SIZE as i32);
        let Some(chunk) = self.get_chunk(ChunkPos {
            x: cx,
            y: cy,
            z: cz,
        }) else {
            return VoxelSample::Loaded(BLOCK_AIR);
        };

        let lx = wx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let ly = wy.rem_euclid(CHUNK_SIZE as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_SIZE as i32) as usize;
        VoxelSample::Loaded(chunk.get(lx, ly, lz))
    }

    /// Mutates a single voxel inside a loaded column, allocating a `ChunkData` slot
    /// on demand when placing a non-air block into an air-only chunk. Returns `false`
    /// if out of world height bounds or the target column is not loaded.
    pub fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block_id: u8) -> bool {
        let world_height = WORLD_HEIGHT_CHUNKS * CHUNK_SIZE as i32;
        if wy < 0 || wy >= world_height {
            return false;
        }

        let cx = wx.div_euclid(CHUNK_SIZE as i32);
        let cz = wz.div_euclid(CHUNK_SIZE as i32);
        if !self.is_column_loaded(cx, cz) {
            return false;
        }

        let cy = wy.div_euclid(CHUNK_SIZE as i32);
        let pos = ChunkPos {
            x: cx,
            y: cy,
            z: cz,
        };
        let lx = wx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let ly = wy.rem_euclid(CHUNK_SIZE as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_SIZE as i32) as usize;

        match self.chunk_map.get(&pos).copied() {
            Some(idx) if idx != AIR_CHUNK => {
                self.chunks[idx as usize].set(lx, ly, lz, block_id);
                true
            }
            _ => {
                if block_id == BLOCK_AIR {
                    return true;
                }
                let mut chunk = ChunkData::new(pos);
                chunk.set(lx, ly, lz, block_id);
                self.insert_chunk(chunk);
                true
            }
        }
    }

    /// O(1) dense removal using `swap_remove`.
    pub fn unload_chunk(&mut self, pos: ChunkPos) {
        self.loaded_columns.remove(&(pos.x, pos.z));
        if let Some(idx) = self.chunk_map.remove(&pos)
            && idx != AIR_CHUNK
        {
            self.remove_chunk_data(idx as usize);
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
