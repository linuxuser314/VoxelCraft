const TILE_SIZE: u32 = 16u;

struct Camera {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

@group(0) @binding(1)
var atlas_tex: texture_2d<f32>;

@group(1) @binding(0)
var<uniform> chunk_offset: vec4<f32>;

struct VertexInput {
    @location(0) packed: u32,
    @location(1) tile: u32,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) @interpolate(flat) shade: f32,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let x = f32(in.packed & 0x1Fu);
    let y = f32((in.packed >> 5u) & 0x1Fu);
    let z = f32((in.packed >> 10u) & 0x1Fu);
    let face = (in.packed >> 15u) & 0x7u;
    let uv_idx = (in.packed >> 18u) & 0x3u;

    var uv = vec2<f32>(0.0, 0.0);
    if uv_idx == 1u { uv = vec2<f32>(1.0, 0.0); }
    else if uv_idx == 2u { uv = vec2<f32>(1.0, 1.0); }
    else if uv_idx == 3u { uv = vec2<f32>(0.0, 1.0); }

    // Simple directional face shading
    var shade = 1.0;
    if face == 2u { shade = 1.0; }       // +Y top (brightest)
    else if face == 3u { shade = 0.55; } // -Y bottom
    else if face == 0u || face == 1u { shade = 0.85; } // ±X
    else { shade = 0.72; }               // ±Z

    let world_pos = vec3<f32>(x, y, z) + chunk_offset.xyz;

    var out: VertexOutput;
    out.clip_pos = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = uv;
    out.tile = in.tile;
    out.shade = shade;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Exact integer texel coordinate inside the horizontal tile strip
    let px = clamp(u32(in.uv.x * f32(TILE_SIZE)), 0u, TILE_SIZE - 1u);
    let py = clamp(u32((1.0 - in.uv.y) * f32(TILE_SIZE)), 0u, TILE_SIZE - 1u);
    let coord = vec2<i32>(i32(in.tile * TILE_SIZE + px), i32(py));
    let color = textureLoad(atlas_tex, coord, 0);
    return vec4<f32>(color.rgb * in.shade, 1.0);
}