struct Camera {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

@group(0) @binding(1)
var block_textures: texture_2d_array<f32>;

@group(0) @binding(2)
var block_sampler: sampler;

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
    if face == 2u { shade = 1.0; }                    // +Y top (brightest)
    else if face == 3u { shade = 0.55; }              // -Y bottom
    else if face == 0u || face == 1u { shade = 0.85; } // ±X
    else { shade = 0.72; }                            // ±Z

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
    let sample_uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    let color = textureSample(block_textures, block_sampler, sample_uv, i32(in.tile));
    return vec4<f32>(color.rgb * in.shade, color.a);
}
