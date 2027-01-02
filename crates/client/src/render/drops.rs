use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use rustc_hash::FxHashMap;
use wgpu::util::DeviceExt;
use world::{BlockRegistry, DropKind, DropPool, DropSnapshot, DropUpdate, Face, ItemRegistry};

use super::camera::{Camera, Frustum};
use super::textures::ItemTextures;

const DROP_CUBE_SIZE: f32 = 0.26;
const DROP_ITEM_SIZE: f32 = 0.34;
const DROP_XP_SIZE: f32 = 0.22;
const DROP_BOB_AMP: f32 = 0.06;
const DROP_BOB_SPEED: f32 = 3.2;
const DROP_SPIN_SPEED: f32 = 2.1;
// WHY: Exponential smoothing bridges 20 TPS server snapshots cleanly without rubber-banding.
const INTERP_RATE: f32 = 18.0;
const MAX_DROP_RENDER_DIST_SQ: f32 = 96.0 * 96.0;

// DropKind discriminant tags packed into GPU instance flags.
const KIND_BLOCK: u32 = 0;
const KIND_ITEM: u32 = 1;
const KIND_XP: u32 = 2;

const DROP_SHADER_WGSL: &str = r#"
struct Camera {
    view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    fog_params: vec4<f32>,
    fog_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

@group(0) @binding(1)
var block_textures: texture_2d_array<f32>;

@group(0) @binding(2)
var block_sampler: sampler;

@group(1) @binding(0)
var item_textures: texture_2d_array<f32>;

@group(1) @binding(1)
var item_sampler: sampler;

struct CubeVertex {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) shade: f32,
};

struct DropInstance {
    @location(3) world_pos: vec3<f32>,
    @location(4) yaw: f32,
    @location(5) scale: f32,
    @location(6) tile_layer: u32,
    @location(7) kind_flags: u32, // 0 = block cube, 1 = item quad, 2 = xp billboard
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile_layer: u32,
    @location(2) @interpolate(flat) kind_flags: u32,
    @location(3) shade: f32,
    @location(4) horiz_dist: f32,
};

fn rotate_y(v: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec3<f32>(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
}

fn apply_fog(shaded: vec3<f32>, horiz_dist: f32) -> vec3<f32> {
    let fog_factor = smoothstep(camera.fog_params.x, camera.fog_params.y, horiz_dist);
    return mix(shaded, camera.fog_color.rgb, fog_factor);
}

@vertex
fn vs_drop(vin: CubeVertex, inst: DropInstance) -> VertexOutput {
    var local_pos = vin.pos;
    var shade = vin.shade;

    if inst.kind_flags == 0u {
        // Spinning 3D block cube.
        local_pos = rotate_y(local_pos * inst.scale, inst.yaw);
    } else if inst.kind_flags == 1u {
        // 2D floating item quad with gentle yaw oscillation.
        local_pos = rotate_y(vec3<f32>(vin.pos.xy * inst.scale * 1.35, 0.0), inst.yaw * 0.45);
        shade = 1.0;
    } else {
        // Camera-facing XP billboard.
        let to_cam = normalize(camera.cam_pos.xyz - inst.world_pos);
        let world_up = select(
            vec3<f32>(0.0, 1.0, 0.0),
            vec3<f32>(0.0, 0.0, 1.0),
            abs(to_cam.y) > 0.99,
        );
        let right = normalize(cross(world_up, to_cam));
        let up = cross(to_cam, right);
        let q = vin.pos.xy * inst.scale * 1.4;
        local_pos = right * q.x + up * q.y;
        shade = 1.0;
    }

    let world_pos = inst.world_pos + local_pos;
    var out: VertexOutput;
    out.clip_pos = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = vin.uv;
    out.tile_layer = inst.tile_layer;
    out.kind_flags = inst.kind_flags;
    out.shade = shade;
    out.horiz_dist = length(world_pos.xz - camera.cam_pos.xz);
    return out;
}

@fragment
fn fs_drop(in: VertexOutput) -> @location(0) vec4<f32> {
    let sample_uv = vec2<f32>(in.uv.x, 1.0 - in.uv.y);
    if in.kind_flags == 0u {
        let color = textureSample(block_textures, block_sampler, sample_uv, i32(in.tile_layer));
        if color.a < 0.5 {
            discard;
        }
        return vec4<f32>(apply_fog(color.rgb * in.shade, in.horiz_dist), 1.0);
    } else if in.kind_flags == 1u {
        let color = textureSample(item_textures, item_sampler, sample_uv, i32(in.tile_layer));
        if color.a < 0.1 {
            discard;
        }
        return vec4<f32>(apply_fog(color.rgb, in.horiz_dist), color.a);
    } else {
        // Procedural glowing XP orb billboard (no external texture asset required).
        let centered = in.uv * 2.0 - vec2<f32>(1.0, 1.0);
        let r = length(centered);
        if r > 1.0 {
            discard;
        }
        let core = smoothstep(1.0, 0.15, r);
        let pulse = 0.85 + 0.15 * sin(in.horiz_dist * 0.25 + f32(in.tile_layer));
        let xp_color = mix(vec3<f32>(0.22, 0.92, 0.28), vec3<f32>(0.78, 1.0, 0.42), core) * pulse;
        return vec4<f32>(apply_fog(xp_color, in.horiz_dist), core * 0.92);
    }
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CubeVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    shade: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DropInstanceGpu {
    world_pos: [f32; 3],
    yaw: f32,
    scale: f32,
    tile_layer: u32,
    kind_flags: u32,
    _pad: u32,
}

struct InterpState {
    render_pos: Vec3,
    target_pos: Vec3,
}

/// Client-side mirror of server drops with smooth position interpolation and
/// client-owned bob/spin animation.
pub struct ClientDropMirror {
    pub pool: DropPool,
    interp: FxHashMap<u64, InterpState>,
    pub anim_time: f32,
}

impl Default for ClientDropMirror {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientDropMirror {
    pub fn new() -> Self {
        Self {
            pool: DropPool::new(),
            interp: FxHashMap::default(),
            anim_time: 0.0,
        }
    }

    pub fn on_spawned(&mut self, snap: DropSnapshot) {
        let pos = Vec3::from_array(snap.pos);
        self.pool.insert_snapshot(snap);
        self.interp.insert(
            snap.id,
            InterpState {
                render_pos: pos,
                target_pos: pos,
            },
        );
    }

    pub fn on_updated(&mut self, updates: &[DropUpdate]) {
        for &upd in updates {
            self.pool.apply_update(upd);
            let target = Vec3::from_array(upd.pos);
            self.interp
                .entry(upd.id)
                .and_modify(|s| s.target_pos = target)
                .or_insert(InterpState {
                    render_pos: target,
                    target_pos: target,
                });
        }
    }

    pub fn on_removed(&mut self, ids: &[u64]) {
        for &id in ids {
            let _ = self.pool.remove_by_id(id);
            self.interp.remove(&id);
        }
    }

    pub fn on_picked_up(&mut self, id: u64) {
        let _ = self.pool.remove_by_id(id);
        self.interp.remove(&id);
    }

    pub fn advance(&mut self, dt: f32) {
        self.anim_time += dt;
        let alpha = 1.0 - (-INTERP_RATE * dt).exp();
        for entity in self.pool.entities() {
            if let Some(state) = self.interp.get_mut(&entity.id) {
                state.render_pos = state.render_pos.lerp(state.target_pos, alpha);
            }
        }
    }

    #[inline]
    pub fn interpolated_pos(&self, id: u64, fallback: Vec3) -> Vec3 {
        self.interp
            .get(&id)
            .map(|s| s.render_pos)
            .unwrap_or(fallback)
    }
}

/// Single-draw-call instanced renderer for dropped blocks, 2D items, and XP orbs.
pub struct DropRenderer {
    // KEEP: Retains GPU texture view/sampler ownership for `bind_group`.
    _item_textures: ItemTextures,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    mesh_vertex_buffer: wgpu::Buffer,
    mesh_index_buffer: wgpu::Buffer,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,
    instances: Vec<DropInstanceGpu>,
}

impl DropRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        camera_bind_group_layout: &wgpu::BindGroupLayout,
        _items: &ItemRegistry,
    ) -> Self {
        // WHY: `ItemRegistry::texture_files` was removed; upload directly from the in-memory atlas.
        let item_textures = ItemTextures::from_baked_atlas(device, queue);

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Drop Item Texture Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Drop Item Texture Bind Group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&item_textures.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&item_textures.sampler),
                },
            ],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Drop Shader"),
            source: wgpu::ShaderSource::Wgsl(DROP_SHADER_WGSL.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Drop Pipeline Layout"),
            bind_group_layouts: &[camera_bind_group_layout, &bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Drop Instanced Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_drop"),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<CubeVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3,
                            1 => Float32x2,
                            2 => Float32
                        ],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<DropInstanceGpu>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            3 => Float32x3,
                            4 => Float32,
                            5 => Float32,
                            6 => Uint32,
                            7 => Uint32
                        ],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_drop"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                // WHY: Item quads and XP billboards must remain visible from both sides.
                cull_mode: None,
                front_face: wgpu::FrontFace::Ccw,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let (verts, indices) = build_drop_mesh();
        let mesh_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Drop Unit Mesh VB"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mesh_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Drop Unit Mesh IB"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let instance_capacity = 256;
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Drop Instance Buffer"),
            size: (instance_capacity * std::mem::size_of::<DropInstanceGpu>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            _item_textures: item_textures,
            pipeline,
            bind_group,
            mesh_vertex_buffer,
            mesh_index_buffer,
            instance_buffer,
            instance_capacity,
            instances: Vec::with_capacity(instance_capacity),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mirror: &ClientDropMirror,
        camera: &Camera,
        frustum: &Frustum,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) {
        self.instances.clear();
        let cam_pos = camera.position;
        let t = mirror.anim_time;

        for entity in mirror.pool.entities() {
            let base_pos = mirror.interpolated_pos(entity.id, entity.pos);
            if base_pos.distance_squared(cam_pos) > MAX_DROP_RENDER_DIST_SQ {
                continue;
            }
            let half = Vec3::splat(0.45);
            if !frustum.intersects_aabb(base_pos - half, base_pos + half) {
                continue;
            }

            let bob = (t * DROP_BOB_SPEED + entity.bob_phase).sin() * DROP_BOB_AMP;
            let yaw = t * DROP_SPIN_SPEED + entity.bob_phase;
            let world_pos = base_pos + Vec3::new(0.0, bob, 0.0);

            let (kind_flags, tile_layer, scale) = match entity.kind {
                DropKind::Block(block_id) => {
                    let tile = blocks.face_tile(block_id, Face::PosZ, Face::PosZ);
                    (KIND_BLOCK, tile, DROP_CUBE_SIZE)
                }
                DropKind::Item(item_id) => {
                    let tile = items.tile(item_id).unwrap_or(0);
                    (KIND_ITEM, tile, DROP_ITEM_SIZE)
                }
                DropKind::Xp => {
                    let xp_scale = DROP_XP_SIZE * (1.0 + (entity.count as f32).min(50.0) * 0.008);
                    (KIND_XP, entity.id as u32, xp_scale)
                }
            };

            self.instances.push(DropInstanceGpu {
                world_pos: world_pos.to_array(),
                yaw,
                scale,
                tile_layer,
                kind_flags,
                _pad: 0,
            });
        }

        if self.instances.is_empty() {
            return;
        }

        if self.instances.len() > self.instance_capacity {
            self.instance_capacity = self.instances.len().next_power_of_two();
            self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Drop Instance Buffer"),
                size: (self.instance_capacity * std::mem::size_of::<DropInstanceGpu>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }

        queue.write_buffer(
            &self.instance_buffer,
            0,
            bytemuck::cast_slice(&self.instances),
        );
    }

    pub fn render<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        main_bind_group: &'a wgpu::BindGroup,
    ) -> (usize, u64) {
        let count = self.instances.len() as u32;
        if count == 0 {
            return (0, 0);
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, main_bind_group, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.mesh_vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.set_index_buffer(self.mesh_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..36, 0, 0..count);
        (1, (count as u64) * 12)
    }
}

/// Builds a unit cube (12 tris, 36 indices) centered at the origin so all drop kinds
/// share a single instanced draw call.
fn build_drop_mesh() -> (Vec<CubeVertex>, Vec<u32>) {
    let h = 0.5_f32;
    let faces: &[(Face, [Vec3; 4], f32)] = &[
        (
            Face::PosX,
            [
                Vec3::new(h, -h, h),
                Vec3::new(h, -h, -h),
                Vec3::new(h, h, -h),
                Vec3::new(h, h, h),
            ],
            0.85,
        ),
        (
            Face::NegX,
            [
                Vec3::new(-h, -h, -h),
                Vec3::new(-h, -h, h),
                Vec3::new(-h, h, h),
                Vec3::new(-h, h, -h),
            ],
            0.85,
        ),
        (
            Face::PosY,
            [
                Vec3::new(-h, h, h),
                Vec3::new(h, h, h),
                Vec3::new(h, h, -h),
                Vec3::new(-h, h, -h),
            ],
            1.0,
        ),
        (
            Face::NegY,
            [
                Vec3::new(-h, -h, -h),
                Vec3::new(h, -h, -h),
                Vec3::new(h, -h, h),
                Vec3::new(-h, -h, h),
            ],
            0.55,
        ),
        (
            Face::PosZ,
            [
                Vec3::new(-h, -h, h),
                Vec3::new(h, -h, h),
                Vec3::new(h, h, h),
                Vec3::new(-h, h, h),
            ],
            0.72,
        ),
        (
            Face::NegZ,
            [
                Vec3::new(h, -h, -h),
                Vec3::new(-h, -h, -h),
                Vec3::new(-h, h, -h),
                Vec3::new(h, h, -h),
            ],
            0.72,
        ),
    ];

    let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut verts = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (f_idx, &(_face, corners, shade)) in faces.iter().enumerate() {
        let base = (f_idx * 4) as u32;
        for c in 0..4 {
            verts.push(CubeVertex {
                pos: corners[c].to_array(),
                uv: uvs[c],
                shade,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    (verts, indices)
}
