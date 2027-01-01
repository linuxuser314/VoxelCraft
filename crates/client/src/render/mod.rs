pub mod camera;
pub mod drops;
pub mod mesh;
pub mod textures;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use wgpu::util::DeviceExt;
use winit::window::Window;
use world::{
    BLOCKS_JSON_PATH, BlockRegistry, CHUNK_SIZE, ChunkData, ChunkPos, DropSnapshot, DropUpdate,
    ITEMS_JSON_PATH, ItemRegistry, World,
};

use crate::telemetry::{DebugMetrics, RenderStats};
use crate::ui::UiOverlay;
use camera::{Camera, Frustum};
use drops::{ClientDropMirror, DropRenderer};
use mesh::{ChunkMeshData, MeshBuffers, PackedVertex, mesh_chunk};
use textures::BlockTextures;

const SKY_COLOR: [f32; 4] = [0.42, 0.68, 0.92, 1.0];

const OUTLINE_SHADER_WGSL: &str = r#"
struct Camera {
    view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    fog_params: vec4<f32>,
    fog_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: Camera;

@group(1) @binding(0)
var<uniform> block_origin: vec4<f32>;

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) @interpolate(flat) progress: f32,
};

@vertex
fn vs_outline(@location(0) pos: vec3<f32>) -> VertexOutput {
    var out: VertexOutput;
    out.clip_pos = camera.view_proj * vec4<f32>(pos + block_origin.xyz, 1.0);
    out.progress = block_origin.w;
    return out;
}

@fragment
fn fs_outline(in: VertexOutput) -> @location(0) vec4<f32> {
    let base = vec3<f32>(0.06, 0.06, 0.08);
    let mining = vec3<f32>(0.98, 0.42, 0.14);
    let color = mix(base, mining, clamp(in.progress, 0.0, 1.0));
    return vec4<f32>(color, 0.88);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    fog_params: [f32; 4],
    fog_color: [f32; 4],
}

struct GpuSubMesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    num_indices: u32,
    bytes: u64,
}

struct ChunkMesh {
    opaque: Option<GpuSubMesh>,
    cutout: Option<GpuSubMesh>,
    translucent: Option<GpuSubMesh>,
    offset_bind_group: wgpu::BindGroup,
}

impl ChunkMesh {
    fn total_bytes(&self) -> u64 {
        let sub_bytes = |s: &Option<GpuSubMesh>| s.as_ref().map_or(0, |m| m.bytes);
        sub_bytes(&self.opaque) + sub_bytes(&self.cutout) + sub_bytes(&self.translucent) + 16
    }
}

/// Optional hardware GPU pass timer using `wgpu::Features::TIMESTAMP_QUERY`.
/// Uses a single-slot async readback state machine so it never maps an in-flight buffer.
struct GpuTimer {
    query_set: wgpu::QuerySet,
    resolve_buffer: wgpu::Buffer,
    readback_buffer: wgpu::Buffer,
    in_flight: bool,
    map_status: Arc<AtomicU8>, // 0 = pending, 1 = ready, 2 = error
    smoothed_ms: Option<f64>,
}

impl GpuTimer {
    fn new(device: &wgpu::Device) -> Self {
        let query_set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("Voxel Pass Timestamp Queries"),
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let resolve_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Timestamp Resolve Buffer"),
            size: 16,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Timestamp Readback Buffer"),
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            query_set,
            resolve_buffer,
            readback_buffer,
            in_flight: false,
            map_status: Arc::new(AtomicU8::new(0)),
            smoothed_ms: None,
        }
    }

    fn poll_result(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !self.in_flight {
            return;
        }
        device.poll(wgpu::Maintain::Poll);
        match self.map_status.load(Ordering::Acquire) {
            1 => {
                {
                    let view = self.readback_buffer.slice(..).get_mapped_range();
                    let timestamps: &[u64] = bytemuck::cast_slice(&view);
                    if timestamps.len() >= 2 && timestamps[1] >= timestamps[0] {
                        let ticks = timestamps[1] - timestamps[0];
                        let ms = ticks as f64 * queue.get_timestamp_period() as f64 * 1e-6;
                        if ms.is_finite() && ms >= 0.0 && ms < 1000.0 {
                            self.smoothed_ms = Some(match self.smoothed_ms {
                                Some(prev) => prev * 0.85 + ms * 0.15,
                                None => ms,
                            });
                        }
                    }
                }
                self.readback_buffer.unmap();
                self.in_flight = false;
            }
            2 => {
                self.in_flight = false;
            }
            _ => {}
        }
    }

    fn begin_readback(&mut self) {
        self.map_status.store(0, Ordering::Release);
        let status = self.map_status.clone();
        self.readback_buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |res| {
                status.store(if res.is_ok() { 1 } else { 2 }, Ordering::Release);
            });
        self.in_flight = true;
    }
}

pub struct Renderer {
    pub camera: Camera,
    pub fog_start: f32,
    pub fog_end: f32,
    registry: BlockRegistry,
    items: ItemRegistry,
    world: World,
    dirty_chunks: FxHashSet<ChunkPos>,
    drop_mirror: ClientDropMirror,
    drop_renderer: DropRenderer,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    opaque_pipeline: wgpu::RenderPipeline,
    cutout_pipeline: wgpu::RenderPipeline,
    translucent_pipeline: wgpu::RenderPipeline,
    outline_pipeline: wgpu::RenderPipeline,
    outline_vertex_buffer: wgpu::Buffer,
    outline_offset_buffer: wgpu::Buffer,
    outline_bind_group: wgpu::BindGroup,
    target_highlight: Option<([i32; 3], f32)>,
    depth_view: wgpu::TextureView,
    camera_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    offset_bind_group_layout: wgpu::BindGroupLayout,
    chunk_meshes: FxHashMap<ChunkPos, ChunkMesh>,
    adapter_name: String,
    backend_name: String,
    gpu_mesh_bytes: u64,
    last_visible_chunks: usize,
    last_draw_calls: usize,
    last_triangles: u64,
    gpu_timer: Option<GpuTimer>,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Self {
        let registry = BlockRegistry::load_from_file(BLOCKS_JSON_PATH);
        let items = ItemRegistry::load_from_file(ITEMS_JSON_PATH);

        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });
        let surface = instance.create_surface(window).unwrap();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("Failed to find a suitable GPU adapter");

        let adapter_info = adapter.get_info();
        let adapter_name = adapter_info.name;
        let backend_name = format!("{:?}", adapter_info.backend);

        let timestamps_supported = adapter
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY);
        let required_features = if timestamps_supported {
            wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        };

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("VoxelCraft Device"),
                    required_features,
                    ..Default::default()
                },
                None,
            )
            .await
            .expect("Failed to create GPU device");

        let gpu_timer = timestamps_supported.then(|| GpuTimer::new(&device));

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let depth_view = create_depth_view(&device, config.width, config.height);
        let block_textures = BlockTextures::load(&device, &queue, &registry.texture_files);

        let camera = Camera::new(config.width as f32 / config.height as f32);
        let fog_start = 160.0;
        let fog_end = 256.0;
        let initial_uniform = CameraUniform {
            view_proj: camera.build_view_proj().to_cols_array_2d(),
            cam_pos: [camera.position.x, camera.position.y, camera.position.z, 0.0],
            fog_params: [fog_start, fog_end, 0.0, 0.0],
            fog_color: SKY_COLOR,
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Camera Uniform Buffer"),
            contents: bytemuck::bytes_of(&initial_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Main Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let offset_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Chunk Offset Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Main Bind Group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&block_textures.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&block_textures.sampler),
                },
            ],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Voxel Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout, &offset_bind_group_layout],
            push_constant_ranges: &[],
        });

        let opaque_pipeline = create_voxel_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            config.format,
            "Voxel Opaque Pipeline",
            "fs_opaque",
            wgpu::BlendState::REPLACE,
            true,
        );
        let cutout_pipeline = create_voxel_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            config.format,
            "Voxel Cutout Pipeline",
            "fs_cutout",
            wgpu::BlendState::REPLACE,
            true,
        );
        let translucent_pipeline = create_voxel_pipeline(
            &device,
            &pipeline_layout,
            &shader,
            config.format,
            "Voxel Translucent Pipeline",
            "fs_translucent",
            wgpu::BlendState::ALPHA_BLENDING,
            false,
        );

        let outline_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Target Block Outline Shader"),
            source: wgpu::ShaderSource::Wgsl(OUTLINE_SHADER_WGSL.into()),
        });
        let outline_pipeline =
            create_outline_pipeline(&device, &pipeline_layout, &outline_shader, config.format);
        let outline_vertices = unit_cube_wireframe_vertices(0.003);
        let outline_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Target Outline Vertex Buffer"),
            contents: bytemuck::cast_slice(&outline_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let outline_offset_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Target Outline Offset Buffer"),
            contents: bytemuck::bytes_of(&[0.0_f32; 4]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let outline_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Target Outline Bind Group"),
            layout: &offset_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: outline_offset_buffer.as_entire_binding(),
            }],
        });

        let drop_renderer = DropRenderer::new(
            &device,
            &queue,
            config.format,
            &bind_group_layout,
            &items,
        );

        Self {
            camera,
            fog_start,
            fog_end,
            registry,
            items,
            world: World::new(),
            dirty_chunks: FxHashSet::default(),
            drop_mirror: ClientDropMirror::new(),
            drop_renderer,
            surface,
            device,
            queue,
            config,
            opaque_pipeline,
            cutout_pipeline,
            translucent_pipeline,
            outline_pipeline,
            outline_vertex_buffer,
            outline_offset_buffer,
            outline_bind_group,
            target_highlight: None,
            depth_view,
            camera_buffer,
            bind_group,
            offset_bind_group_layout,
            chunk_meshes: FxHashMap::default(),
            adapter_name,
            backend_name,
            gpu_mesh_bytes: 0,
            last_visible_chunks: 0,
            last_draw_calls: 0,
            last_triangles: 0,
            gpu_timer,
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn registry(&self) -> &BlockRegistry {
        &self.registry
    }

    pub fn items(&self) -> &ItemRegistry {
        &self.items
    }

    pub fn set_target_highlight(&mut self, target: Option<([i32; 3], f32)>) {
        self.target_highlight = target;
    }

    pub fn on_drop_spawned(&mut self, snap: DropSnapshot) {
        self.drop_mirror.on_spawned(snap);
    }

    pub fn on_drops_updated(&mut self, updates: &[DropUpdate]) {
        self.drop_mirror.on_updated(updates);
    }

    pub fn on_drops_removed(&mut self, ids: &[u64]) {
        self.drop_mirror.on_removed(ids);
    }

    pub fn on_drop_picked_up(&mut self, id: u64) {
        self.drop_mirror.on_picked_up(id);
    }

    pub fn advance_drops(&mut self, dt: f32) {
        self.drop_mirror.advance(dt);
    }

    pub fn render_stats(&self) -> RenderStats {
        RenderStats {
            adapter_name: self.adapter_name.clone(),
            backend_name: self.backend_name.clone(),
            loaded_chunks: self.world.chunks.len(),
            meshed_chunks: self.chunk_meshes.len(),
            visible_chunks: self.last_visible_chunks,
            dirty_chunks: self.dirty_chunks.len(),
            draw_calls: self.last_draw_calls,
            triangles: self.last_triangles,
            voxel_ram_bytes: (self.world.chunks.len() * std::mem::size_of::<ChunkData>()) as u64,
            gpu_mesh_bytes: self.gpu_mesh_bytes,
            gpu_pass_ms: self.gpu_timer.as_ref().and_then(|t| t.smoothed_ms),
            gpu_timestamps_supported: self.gpu_timer.is_some(),
        }
    }

    pub fn mark_column_loaded(&mut self, cx: i32, cz: i32) {
        self.world.mark_column_loaded(cx, cz);
    }

    /// Applies an authoritative voxel update and marks the chunk + any touched
    /// border-neighbor chunks dirty for immediate remeshing.
    pub fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block_id: u8) {
        if !self.world.set_block(wx, wy, wz, block_id) {
            return;
        }
        let cx = wx.div_euclid(CHUNK_SIZE as i32);
        let cy = wy.div_euclid(CHUNK_SIZE as i32);
        let cz = wz.div_euclid(CHUNK_SIZE as i32);
        let lx = wx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let ly = wy.rem_euclid(CHUNK_SIZE as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_SIZE as i32) as usize;

        self.dirty_chunks.insert(ChunkPos { x: cx, y: cy, z: cz });

        let max = CHUNK_SIZE - 1;
        if lx == 0 {
            self.mark_dirty_if_loaded(ChunkPos { x: cx - 1, y: cy, z: cz });
        } else if lx == max {
            self.mark_dirty_if_loaded(ChunkPos { x: cx + 1, y: cy, z: cz });
        }
        if ly == 0 {
            self.mark_dirty_if_loaded(ChunkPos { x: cx, y: cy - 1, z: cz });
        } else if ly == max {
            self.mark_dirty_if_loaded(ChunkPos { x: cx, y: cy + 1, z: cz });
        }
        if lz == 0 {
            self.mark_dirty_if_loaded(ChunkPos { x: cx, y: cy, z: cz - 1 });
        } else if lz == max {
            self.mark_dirty_if_loaded(ChunkPos { x: cx, y: cy, z: cz + 1 });
        }
    }

    #[inline]
    fn mark_dirty_if_loaded(&mut self, pos: ChunkPos) {
        if self.world.get_chunk(pos).is_some() {
            self.dirty_chunks.insert(pos);
        }
    }

    /// Stores incoming chunk data and queues it + loaded orthogonal neighbors for meshing.
    pub fn upload_chunk(&mut self, chunk: ChunkData) {
        let pos = chunk.pos;
        self.world.insert_chunk(chunk);
        self.dirty_chunks.insert(pos);

        for npos in neighbor_positions(pos) {
            self.mark_dirty_if_loaded(npos);
        }
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) {
        self.world.unload_chunk(pos);
        self.dirty_chunks.remove(&pos);
        if let Some(removed) = self.chunk_meshes.remove(&pos) {
            self.gpu_mesh_bytes = self.gpu_mesh_bytes.saturating_sub(removed.total_bytes());
        }
    }

    /// Builds up to `max_meshes` dirty chunk meshes in parallel (closest to camera first)
    /// and uploads the resulting GPU buffers.
    pub fn flush_dirty_meshes(&mut self, max_meshes: usize) {
        if self.dirty_chunks.is_empty() || max_meshes == 0 {
            return;
        }

        let cam_cx = (self.camera.position.x / CHUNK_SIZE as f32).floor() as i32;
        let cam_cy = (self.camera.position.y / CHUNK_SIZE as f32).floor() as i32;
        let cam_cz = (self.camera.position.z / CHUNK_SIZE as f32).floor() as i32;

        let mut candidates: Vec<ChunkPos> = self.dirty_chunks.iter().copied().collect();
        candidates.sort_unstable_by_key(|p| {
            let dx = p.x - cam_cx;
            let dy = p.y - cam_cy;
            let dz = p.z - cam_cz;
            dx * dx + dy * dy + dz * dz
        });
        candidates.truncate(max_meshes);

        for &pos in &candidates {
            self.dirty_chunks.remove(&pos);
        }

        let world = &self.world;
        let registry = &self.registry;
        let built: Vec<(ChunkPos, ChunkMeshData)> = candidates
            .par_iter()
            .filter_map(|&pos| {
                let chunk = world.get_chunk(pos)?;
                let neighbors = [
                    world.get_chunk(ChunkPos { x: pos.x + 1, ..pos }),
                    world.get_chunk(ChunkPos { x: pos.x - 1, ..pos }),
                    world.get_chunk(ChunkPos { y: pos.y + 1, ..pos }),
                    world.get_chunk(ChunkPos { y: pos.y - 1, ..pos }),
                    world.get_chunk(ChunkPos { z: pos.z + 1, ..pos }),
                    world.get_chunk(ChunkPos { z: pos.z - 1, ..pos }),
                ];
                Some((pos, mesh_chunk(chunk, neighbors, registry)))
            })
            .collect();

        for (pos, mesh_data) in built {
            let opaque = upload_sub_mesh(&self.device, &mesh_data.opaque);
            let cutout = upload_sub_mesh(&self.device, &mesh_data.cutout);
            let translucent = upload_sub_mesh(&self.device, &mesh_data.translucent);

            if opaque.is_none() && cutout.is_none() && translucent.is_none() {
                if let Some(removed) = self.chunk_meshes.remove(&pos) {
                    self.gpu_mesh_bytes = self.gpu_mesh_bytes.saturating_sub(removed.total_bytes());
                }
                continue;
            }

            if let Some(existing) = self.chunk_meshes.get_mut(&pos) {
                self.gpu_mesh_bytes = self.gpu_mesh_bytes.saturating_sub(existing.total_bytes());
                existing.opaque = opaque;
                existing.cutout = cutout;
                existing.translucent = translucent;
                self.gpu_mesh_bytes += existing.total_bytes();
            } else {
                let offset: [f32; 4] = [
                    (pos.x * CHUNK_SIZE as i32) as f32,
                    (pos.y * CHUNK_SIZE as i32) as f32,
                    (pos.z * CHUNK_SIZE as i32) as f32,
                    0.0,
                ];
                let offset_buffer =
                    self.device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Chunk Offset Buffer"),
                            contents: bytemuck::bytes_of(&offset),
                            usage: wgpu::BufferUsages::UNIFORM,
                        });
                let offset_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Chunk Offset Bind Group"),
                    layout: &self.offset_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: offset_buffer.as_entire_binding(),
                    }],
                });

                let mesh = ChunkMesh {
                    opaque,
                    cutout,
                    translucent,
                    offset_bind_group,
                };
                self.gpu_mesh_bytes += mesh.total_bytes();
                self.chunk_meshes.insert(pos, mesh);
            }
        }
    }

    pub fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
            self.depth_view = create_depth_view(&self.device, self.config.width, self.config.height);
            self.camera.aspect = self.config.width as f32 / self.config.height as f32;
        }
    }

    pub fn render(
        &mut self,
        window: &Window,
        ui: &mut UiOverlay,
        metrics: &mut DebugMetrics,
    ) -> Result<(), wgpu::SurfaceError> {
        if let Some(timer) = self.gpu_timer.as_mut() {
            timer.poll_result(&self.device, &self.queue);
        }

        let view_proj = self.camera.build_view_proj();
        let frustum = Frustum::from_view_proj(view_proj);
        let uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            cam_pos: [
                self.camera.position.x,
                self.camera.position.y,
                self.camera.position.z,
                0.0,
            ],
            fog_params: [self.fog_start, self.fog_end, 0.0, 0.0],
            fog_color: SKY_COLOR,
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));

        if let Some(([wx, wy, wz], progress)) = self.target_highlight {
            let origin: [f32; 4] = [wx as f32, wy as f32, wz as f32, progress];
            self.queue
                .write_buffer(&self.outline_offset_buffer, 0, bytemuck::bytes_of(&origin));
        }

        self.drop_renderer.prepare(
            &self.device,
            &self.queue,
            &self.drop_mirror,
            &self.camera,
            &frustum,
            &self.registry,
            &self.items,
        );

        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        // Frustum-cull visible chunks once per frame and reuse across all 3 material passes.
        let chunk_f = CHUNK_SIZE as f32;
        let half_chunk = Vec3::splat(chunk_f * 0.5);
        let cam_pos = self.camera.position;
        let mut visible: Vec<(&ChunkMesh, f32)> = Vec::with_capacity(self.chunk_meshes.len());
        for (&pos, mesh) in &self.chunk_meshes {
            let min = Vec3::new(
                pos.x as f32 * chunk_f,
                pos.y as f32 * chunk_f,
                pos.z as f32 * chunk_f,
            );
            let max = min + Vec3::splat(chunk_f);
            if frustum.intersects_aabb(min, max) {
                let dist_sq = (min + half_chunk - cam_pos).length_squared();
                visible.push((mesh, dist_sq));
            }
        }

        let mut draw_calls = 0usize;
        let mut triangles = 0u64;
        let record_timestamps = self.gpu_timer.as_ref().is_some_and(|t| !t.in_flight);

        // Pass 1: 3D voxel world (opaque -> cutout -> back-to-front translucent -> target outline)
        {
            let timestamp_writes = if record_timestamps {
                self.gpu_timer.as_ref().map(|t| wgpu::RenderPassTimestampWrites {
                    query_set: &t.query_set,
                    beginning_of_pass_write_index: Some(0),
                    end_of_pass_write_index: Some(1),
                })
            } else {
                None
            };

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Voxel Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: SKY_COLOR[0] as f64,
                            g: SKY_COLOR[1] as f64,
                            b: SKY_COLOR[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes,
                occlusion_query_set: None,
            });

            pass.set_bind_group(0, &self.bind_group, &[]);

            // 1a. Opaque terrain (full early-Z)
            pass.set_pipeline(&self.opaque_pipeline);
            for &(mesh, _) in &visible {
                if let Some(sub) = &mesh.opaque {
                    draw_sub_mesh(&mut pass, &mesh.offset_bind_group, sub);
                    draw_calls += 1;
                    triangles += (sub.num_indices / 3) as u64;
                }
            }

            // 1b. Cutout blocks (leaves, glass — alpha-tested with depth writes)
            pass.set_pipeline(&self.cutout_pipeline);
            for &(mesh, _) in &visible {
                if let Some(sub) = &mesh.cutout {
                    draw_sub_mesh(&mut pass, &mesh.offset_bind_group, sub);
                    draw_calls += 1;
                    triangles += (sub.num_indices / 3) as u64;
                }
            }

            // 1c. Dropped blocks, 2D items, and XP orbs (before translucent water so depth interacts cleanly)
            let (drop_draws, drop_tris) = self.drop_renderer.render(&mut pass, &self.bind_group);
            draw_calls += drop_draws;
            triangles += drop_tris;

            // 1d. Translucent blocks (water — back-to-front alpha blended)
            let mut translucent_list: Vec<(&ChunkMesh, f32)> = visible
                .iter()
                .copied()
                .filter(|(m, _)| m.translucent.is_some())
                .collect();
            if !translucent_list.is_empty() {
                translucent_list.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
                pass.set_pipeline(&self.translucent_pipeline);
                for (mesh, _) in translucent_list {
                    if let Some(sub) = &mesh.translucent {
                        draw_sub_mesh(&mut pass, &mesh.offset_bind_group, sub);
                        draw_calls += 1;
                        triangles += (sub.num_indices / 3) as u64;
                    }
                }
            }

            // 1e. Targeted block wireframe outline
            if self.target_highlight.is_some() {
                pass.set_pipeline(&self.outline_pipeline);
                pass.set_bind_group(1, &self.outline_bind_group, &[]);
                pass.set_vertex_buffer(0, self.outline_vertex_buffer.slice(..));
                pass.draw(0..24, 0..1);
                draw_calls += 1;
            }
        }

        if record_timestamps {
            if let Some(timer) = self.gpu_timer.as_ref() {
                encoder.resolve_query_set(&timer.query_set, 0..2, &timer.resolve_buffer, 0);
                encoder.copy_buffer_to_buffer(&timer.resolve_buffer, 0, &timer.readback_buffer, 0, 16);
            }
        }

        self.last_visible_chunks = visible.len();
        self.last_draw_calls = draw_calls;
        self.last_triangles = triangles;
        metrics.render = self.render_stats();

        // Pass 2: UI / HUD / egui overlay on top of the 3D world
        let ui_cmds = ui.render_pass(
            window,
            &self.device,
            &self.queue,
            &mut encoder,
            &view,
            [self.config.width, self.config.height],
            metrics,
        );

        self.queue
            .submit(ui_cmds.into_iter().chain(std::iter::once(encoder.finish())));

        if record_timestamps {
            if let Some(timer) = self.gpu_timer.as_mut() {
                timer.begin_readback();
            }
        }

        output.present();
        Ok(())
    }
}

fn upload_sub_mesh(device: &wgpu::Device, bufs: &MeshBuffers) -> Option<GpuSubMesh> {
    if bufs.is_empty() {
        return None;
    }
    let vert_bytes = bytemuck::cast_slice(&bufs.vertices);
    let idx_bytes = bytemuck::cast_slice(&bufs.indices);
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Chunk Vertex Buffer"),
        contents: vert_bytes,
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Chunk Index Buffer"),
        contents: idx_bytes,
        usage: wgpu::BufferUsages::INDEX,
    });
    Some(GpuSubMesh {
        vertex_buffer,
        index_buffer,
        num_indices: bufs.indices.len() as u32,
        bytes: (vert_bytes.len() + idx_bytes.len()) as u64,
    })
}

#[inline]
fn draw_sub_mesh<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    offset_bind_group: &'a wgpu::BindGroup,
    sub: &'a GpuSubMesh,
) {
    pass.set_bind_group(1, offset_bind_group, &[]);
    pass.set_vertex_buffer(0, sub.vertex_buffer.slice(..));
    pass.set_index_buffer(sub.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..sub.num_indices, 0, 0..1);
}

#[allow(clippy::too_many_arguments)]
fn create_voxel_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    label: &str,
    frag_entry: &str,
    blend: wgpu::BlendState,
    depth_write_enabled: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<PackedVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Uint32, 1 => Uint32],
            }],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(frag_entry),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(blend),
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
            depth_write_enabled,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn create_outline_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Target Block Outline Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_outline"),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<[f32; 3]>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3],
            }],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_outline"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

/// 12 edges (24 line-list vertices) slightly inflated by `eps` to prevent z-fighting.
fn unit_cube_wireframe_vertices(eps: f32) -> [[f32; 3]; 24] {
    let a = -eps;
    let b = 1.0 + eps;
    [
        // Bottom loop
        [a, a, a], [b, a, a],
        [b, a, a], [b, a, b],
        [b, a, b], [a, a, b],
        [a, a, b], [a, a, a],
        // Top loop
        [a, b, a], [b, b, a],
        [b, b, a], [b, b, b],
        [b, b, b], [a, b, b],
        [a, b, b], [a, b, a],
        // Vertical pillars
        [a, a, a], [a, b, a],
        [b, a, a], [b, b, a],
        [b, a, b], [b, b, b],
        [a, a, b], [a, b, b],
    ]
}

#[inline]
fn neighbor_positions(pos: ChunkPos) -> [ChunkPos; 6] {
    [
        ChunkPos { x: pos.x + 1, ..pos },
        ChunkPos { x: pos.x - 1, ..pos },
        ChunkPos { y: pos.y + 1, ..pos },
        ChunkPos { y: pos.y - 1, ..pos },
        ChunkPos { z: pos.z + 1, ..pos },
        ChunkPos { z: pos.z - 1, ..pos },
    ]
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}
