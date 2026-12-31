use bytemuck::{Pod, Zeroable};
use world::{BLOCK_AIR, BlockRegistry, CHUNK_SIZE, ChunkData, Face, RenderMode, ResolvedBlock};

/// Packed vertex layout (8 bytes total):
/// - `data`:
///     bits  0..5 : local x (0..=16)
///     bits  5..10: local y (0..=16)
///     bits 10..15: local z (0..=16)
///     bits 15..18: face_dir (0:+X, 1:-X, 2:+Y, 3:-Y, 4:+Z, 5:-Z)
///     bits 18..20: corner uv index (0..3)
/// - `tile`: texture array layer index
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

pub struct MeshBuffers {
    pub vertices: Vec<PackedVertex>,
    pub indices: Vec<u32>,
}

impl MeshBuffers {
    fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    fn with_capacity(verts: usize, idxs: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(verts),
            indices: Vec::with_capacity(idxs),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

pub struct ChunkMeshData {
    pub opaque: MeshBuffers,
    pub cutout: MeshBuffers,
    pub translucent: MeshBuffers,
}

/// Optional orthogonal neighbors ordered by `Face::index()`:
/// `[+X, -X, +Y, -Y, +Z, -Z]`.
pub type ChunkNeighbors<'a> = [Option<&'a ChunkData>; 6];

#[inline]
fn should_render_face(
    block: u8,
    block_def: &ResolvedBlock,
    neighbor: u8,
    registry: &BlockRegistry,
) -> bool {
    if neighbor == BLOCK_AIR {
        return true;
    }
    let neighbor_def = registry.get(neighbor);
    if neighbor_def.render == RenderMode::Opaque {
        return false;
    }
    if neighbor == block {
        return !block_def.cull_same;
    }
    true
}

/// Cross-chunk neighbor-culled face mesher split into opaque, cutout, and translucent passes.
pub fn mesh_chunk(
    chunk: &ChunkData,
    neighbors: ChunkNeighbors<'_>,
    registry: &BlockRegistry,
) -> ChunkMeshData {
    let mut opaque = MeshBuffers::with_capacity(2048, 3072);
    let mut cutout = MeshBuffers::new();
    let mut translucent = MeshBuffers::new();

    // 4 CCW quad corners per face, ordered to match `Face::ALL`.
    const FACE_CORNERS: [(Face, [[u32; 3]; 4]); 6] = [
        (Face::PosX, [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]]),
        (Face::NegX, [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]]),
        (Face::PosY, [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]]),
        (Face::NegY, [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]),
        (Face::PosZ, [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]]),
        (Face::NegZ, [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]]),
    ];

    let max = CHUNK_SIZE as i32;

    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if block == BLOCK_AIR {
                    continue;
                }
                let block_def = registry.get(block);
                let target = match block_def.render {
                    RenderMode::Opaque => &mut opaque,
                    RenderMode::Cutout => &mut cutout,
                    RenderMode::Translucent => &mut translucent,
                };

                for &(face, corners) in &FACE_CORNERS {
                    let (dx, dy, dz) = face.offset();
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    let nz = z as i32 + dz;

                    let neighbor = if nx < 0 {
                        neighbors[Face::NegX.index()]
                            .map_or(BLOCK_AIR, |n| n.get(CHUNK_SIZE - 1, y, z))
                    } else if nx >= max {
                        neighbors[Face::PosX.index()].map_or(BLOCK_AIR, |n| n.get(0, y, z))
                    } else if ny < 0 {
                        neighbors[Face::NegY.index()]
                            .map_or(BLOCK_AIR, |n| n.get(x, CHUNK_SIZE - 1, z))
                    } else if ny >= max {
                        neighbors[Face::PosY.index()].map_or(BLOCK_AIR, |n| n.get(x, 0, z))
                    } else if nz < 0 {
                        neighbors[Face::NegZ.index()]
                            .map_or(BLOCK_AIR, |n| n.get(x, y, CHUNK_SIZE - 1))
                    } else if nz >= max {
                        neighbors[Face::PosZ.index()].map_or(BLOCK_AIR, |n| n.get(x, y, 0))
                    } else {
                        chunk.get(nx as usize, ny as usize, nz as usize)
                    };

                    if should_render_face(block, block_def, neighbor, registry) {
                        // Default facing (`Face::PosZ`) until per-block orientation metadata is added.
                        let tile = registry.face_tile(block, face, Face::PosZ);
                        let face_id = face as u32;
                        let base = target.vertices.len() as u32;
                        for (uv_idx, c) in corners.iter().enumerate() {
                            target.vertices.push(PackedVertex::pack(
                                x as u32 + c[0],
                                y as u32 + c[1],
                                z as u32 + c[2],
                                face_id,
                                uv_idx as u32,
                                tile,
                            ));
                        }
                        target.indices.extend_from_slice(&[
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

    ChunkMeshData {
        opaque,
        cutout,
        translucent,
    }
}

