use bytemuck::{Pod, Zeroable};
use world::{BLOCK_AIR, CHUNK_SIZE, ChunkData};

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
                if block == BLOCK_AIR {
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
                        chunk.get(nx as usize, ny as usize, nz as usize) == BLOCK_AIR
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
