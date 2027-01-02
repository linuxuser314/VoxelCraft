use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use rustc_hash::FxHashMap;
use wgpu::util::DeviceExt;
use world::{MobKind, MobSnapshot, MobUpdate};

use super::camera::{Camera, Frustum};

// WHY: Exponential smoothing bridges 20 TPS server snapshots cleanly without rubber-banding.
const INTERP_RATE: f32 = 16.0;
const MAX_MOB_RENDER_DIST_SQ: f32 = 128.0 * 128.0;

const MOB_SHADER_WGSL: &str = r#"
struct Camera {
    view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    fog_params: vec4<f32>,
    fog_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

struct BoxVertex {
    @location(0) pos: vec3<f32>,
    @location(1) shade: f32,
};

struct PartInstance {
    @location(2) world_origin: vec3<f32>,
    @location(3) yaw: f32,
    @location(4) local_offset: vec3<f32>,
    @location(5) leg_pitch: f32,
    @location(6) size: vec3<f32>,
    @location(7) pivot_y: f32,
    @location(8) color: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) horiz_dist: f32,
};

fn rotate_y(v: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec3<f32>(v.x * c - v.z * s, v.y, v.x * s + v.z * c);
}

fn rotate_z(v: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec3<f32>(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
}

@vertex
fn vs_mob(vin: BoxVertex, inst: PartInstance) -> VertexOutput {
    // Scale unit cube around part center, apply leg swing around top pivot, then rotate by mob yaw.
    var p = vin.pos * inst.size;
    if abs(inst.leg_pitch) > 0.0001 {
        p.y -= inst.pivot_y;
        p = rotate_z(p, inst.leg_pitch);
        p.y += inst.pivot_y;
    }
    let local = p + inst.local_offset;
    let world_pos = inst.world_origin + rotate_y(local, inst.yaw);

    var out: VertexOutput;
    out.clip_pos = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.color = inst.color * vin.shade;
    out.horiz_dist = length(world_pos.xz - camera.cam_pos.xz);
    return out;
}

@fragment
fn fs_mob(in: VertexOutput) -> @location(0) vec4<f32> {
    let fog_factor = smoothstep(camera.fog_params.x, camera.fog_params.y, in.horiz_dist);
    let final_rgb = mix(in.color, camera.fog_color.rgb, fog_factor);
    return vec4<f32>(final_rgb, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BoxVertex {
    pos: [f32; 3],
    shade: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PartInstanceGpu {
    world_origin: [f32; 3],
    yaw: f32,
    local_offset: [f32; 3],
    leg_pitch: f32,
    size: [f32; 3],
    pivot_y: f32,
    color: [f32; 3],
    _pad: f32,
}

struct MobInterp {
    kind: MobKind,
    render_pos: Vec3,
    target_pos: Vec3,
    render_yaw: f32,
    target_yaw: f32,
    walking: bool,
    walk_phase: f32,
    health: u8,
    hurt_flash: f32,
}

/// Client-side mirror of server mobs with smooth interpolation and leg walk animation.
pub struct ClientMobMirror {
    mobs: FxHashMap<u64, MobInterp>,
}

impl Default for ClientMobMirror {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientMobMirror {
    pub fn new() -> Self {
        Self {
            mobs: FxHashMap::default(),
        }
    }

    pub fn on_spawned(&mut self, snap: MobSnapshot) {
        let pos = Vec3::from_array(snap.pos);
        self.mobs.insert(
            snap.id,
            MobInterp {
                kind: snap.kind,
                render_pos: pos,
                target_pos: pos,
                render_yaw: snap.yaw,
                target_yaw: snap.yaw,
                walking: snap.walking,
                walk_phase: 0.0,
                health: snap.health,
                hurt_flash: 0.0,
            },
        );
    }

    pub fn on_updated(&mut self, updates: &[MobUpdate]) {
        for &upd in updates {
            let target = Vec3::from_array(upd.pos);
            if let Some(m) = self.mobs.get_mut(&upd.id) {
                if upd.health < m.health {
                    m.hurt_flash = 0.25;
                }
                m.health = upd.health;
                m.target_pos = target;
                m.target_yaw = upd.yaw;
                m.walking = upd.walking;
            }
        }
    }

    pub fn on_removed(&mut self, ids: &[u64]) {
        for &id in ids {
            self.mobs.remove(&id);
        }
    }

    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<(u64, f32)> {
        let dir = dir.normalize_or_zero();
        if dir.length_squared() < 1e-6 || max_dist <= 0.0 {
            return None;
        }
        let mut best: Option<(u64, f32)> = None;
        for (&id, m) in &self.mobs {
            let specs = m.kind.specs();
            let aabb = world::Aabb::from_feet(m.render_pos, specs.half_width, specs.height);
            if let Some(t) = ray_aabb_distance(origin, dir, aabb.min, aabb.max, max_dist)
                && best.is_none_or(|(_, bt)| t < bt)
            {
                best = Some((id, t));
            }
        }
        best
    }

    pub fn advance(&mut self, dt: f32) {
        let alpha = 1.0 - (-INTERP_RATE * dt).exp();
        for m in self.mobs.values_mut() {
            m.render_pos = m.render_pos.lerp(m.target_pos, alpha);
            let mut dyaw = m.target_yaw - m.render_yaw;
            while dyaw > std::f32::consts::PI {
                dyaw -= std::f32::consts::TAU;
            }
            while dyaw < -std::f32::consts::PI {
                dyaw += std::f32::consts::TAU;
            }
            m.render_yaw += dyaw * alpha;
            if m.walking {
                m.walk_phase += dt * 9.0;
            } else {
                m.walk_phase *= 1.0 - (10.0 * dt).min(1.0);
            }
            if m.hurt_flash > 0.0 {
                m.hurt_flash = (m.hurt_flash - dt).max(0.0);
            }
        }
    }
}

fn ray_aabb_distance(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3, max_dist: f32) -> Option<f32> {
    let mut tmin = 0.0_f32;
    let mut tmax = max_dist;
    for axis in 0..3 {
        let o = origin[axis];
        let d = dir[axis];
        let lo = min[axis];
        let hi = max[axis];
        if d.abs() < 1e-6 {
            if o < lo || o > hi {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (lo - o) * inv;
            let mut t2 = (hi - o) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }
    Some(tmin)
}

/// Instanced blocky mob renderer (7 unit-cube parts per pig in a single draw call).
pub struct MobRenderer {
    pipeline: wgpu::RenderPipeline,
    mesh_vertex_buffer: wgpu::Buffer,
    mesh_index_buffer: wgpu::Buffer,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,
    instances: Vec<PartInstanceGpu>,
}

impl MobRenderer {
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        camera_bind_group_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mob Shader"),
            source: wgpu::ShaderSource::Wgsl(MOB_SHADER_WGSL.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mob Pipeline Layout"),
            bind_group_layouts: &[camera_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Mob Instanced Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mob"),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<BoxVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3,
                            1 => Float32
                        ],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<PartInstanceGpu>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            2 => Float32x3,
                            3 => Float32,
                            4 => Float32x3,
                            5 => Float32,
                            6 => Float32x3,
                            7 => Float32,
                            8 => Float32x3
                        ],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mob"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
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

        let (verts, indices) = build_unit_box();
        let mesh_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mob Unit Box VB"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mesh_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mob Unit Box IB"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let instance_capacity = 128;
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mob Instance Buffer"),
            size: (instance_capacity * std::mem::size_of::<PartInstanceGpu>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            mesh_vertex_buffer,
            mesh_index_buffer,
            instance_buffer,
            instance_capacity,
            instances: Vec::with_capacity(instance_capacity),
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mirror: &ClientMobMirror,
        camera: &Camera,
        frustum: &Frustum,
    ) {
        self.instances.clear();
        let cam_pos = camera.position;

        for m in mirror.mobs.values() {
            if m.kind != MobKind::Pig {
                continue;
            }
            if m.render_pos.distance_squared(cam_pos) > MAX_MOB_RENDER_DIST_SQ {
                continue;
            }
            let min = m.render_pos - Vec3::new(0.6, 0.0, 0.6);
            let max = m.render_pos + Vec3::new(0.6, 1.0, 0.6);
            if !frustum.intersects_aabb(min, max) {
                continue;
            }

            let origin = m.render_pos.to_array();
            let yaw = m.render_yaw;
            let swing = if m.walking {
                m.walk_phase.sin() * 0.45
            } else {
                0.0
            };

            let hurt = m.hurt_flash > 0.0;
            let pink = if hurt { [0.95, 0.25, 0.25] } else { [0.94, 0.64, 0.64] };
            let snout_pink = if hurt { [0.90, 0.18, 0.18] } else { [0.89, 0.50, 0.52] };
            let leg_pink = if hurt { [0.88, 0.20, 0.20] } else { [0.88, 0.57, 0.57] };

            let push_part = |list: &mut Vec<PartInstanceGpu>,
                             offset: [f32; 3],
                             size: [f32; 3],
                             color: [f32; 3],
                             leg_pitch: f32,
                             pivot_y: f32| {
                list.push(PartInstanceGpu {
                    world_origin: origin,
                    yaw,
                    local_offset: offset,
                    leg_pitch,
                    size,
                    pivot_y,
                    color,
                    _pad: 0.0,
                });
            };

            // Local +X faces forward (matches MobBody::yaw cos/sin convention).
            // Body
            push_part(&mut self.instances, [0.0, 0.52, 0.0], [0.96, 0.52, 0.60], pink, 0.0, 0.0);
            // Head
            push_part(&mut self.instances, [0.60, 0.66, 0.0], [0.46, 0.46, 0.46], pink, 0.0, 0.0);
            // Snout
            push_part(
                &mut self.instances,
                [0.86, 0.58, 0.0],
                [0.10, 0.18, 0.24],
                snout_pink,
                0.0,
                0.0,
            );
            // 4 legs (pivot around top of leg at y = +0.16 from leg center)
            push_part(&mut self.instances, [0.30, 0.16, 0.18], [0.22, 0.32, 0.22], leg_pink, swing, 0.16);
            push_part(&mut self.instances, [0.30, 0.16, -0.18], [0.22, 0.32, 0.22], leg_pink, -swing, 0.16);
            push_part(&mut self.instances, [-0.30, 0.16, 0.18], [0.22, 0.32, 0.22], leg_pink, -swing, 0.16);
            push_part(&mut self.instances, [-0.30, 0.16, -0.18], [0.22, 0.32, 0.22], leg_pink, swing, 0.16);
        }

        if self.instances.is_empty() {
            return;
        }

        if self.instances.len() > self.instance_capacity {
            self.instance_capacity = self.instances.len().next_power_of_two();
            self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Mob Instance Buffer"),
                size: (self.instance_capacity * std::mem::size_of::<PartInstanceGpu>()) as u64,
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
        pass.set_vertex_buffer(0, self.mesh_vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
        pass.set_index_buffer(self.mesh_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..36, 0, 0..count);
        (1, (count as u64) * 12)
    }
}

fn build_unit_box() -> (Vec<BoxVertex>, Vec<u32>) {
    let h = 0.5_f32;
    let faces: &[([Vec3; 4], f32)] = &[
        // +X
        (
            [
                Vec3::new(h, -h, h),
                Vec3::new(h, -h, -h),
                Vec3::new(h, h, -h),
                Vec3::new(h, h, h),
            ],
            0.88,
        ),
        // -X
        (
            [
                Vec3::new(-h, -h, -h),
                Vec3::new(-h, -h, h),
                Vec3::new(-h, h, h),
                Vec3::new(-h, h, -h),
            ],
            0.82,
        ),
        // +Y
        (
            [
                Vec3::new(-h, h, h),
                Vec3::new(h, h, h),
                Vec3::new(h, h, -h),
                Vec3::new(-h, h, -h),
            ],
            1.0,
        ),
        // -Y
        (
            [
                Vec3::new(-h, -h, -h),
                Vec3::new(h, -h, -h),
                Vec3::new(h, -h, h),
                Vec3::new(-h, -h, h),
            ],
            0.58,
        ),
        // +Z
        (
            [
                Vec3::new(-h, -h, h),
                Vec3::new(h, -h, h),
                Vec3::new(h, h, h),
                Vec3::new(-h, h, h),
            ],
            0.76,
        ),
        // -Z
        (
            [
                Vec3::new(h, -h, -h),
                Vec3::new(-h, -h, -h),
                Vec3::new(-h, h, -h),
                Vec3::new(h, h, -h),
            ],
            0.76,
        ),
    ];

    let mut verts = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (f_idx, &(corners, shade)) in faces.iter().enumerate() {
        let base = (f_idx * 4) as u32;
        for corner in corners {
            verts.push(BoxVertex {
                pos: corner.to_array(),
                shade,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (verts, indices)
}
