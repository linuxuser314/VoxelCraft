pub mod camera;
pub mod mesh;
pub mod textures;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;
use world::{BLOCKS_JSON_PATH, BlockRegistry, CHUNK_SIZE, ChunkData, ChunkPos, World};

use crate::ui::UiOverlay;
use camera::{Camera, Frustum};
use mesh::{ChunkMeshData, MeshBuffers, PackedVertex, mesh_chunk};
use textures::BlockTextures;

const SKY_COLOR: [f32; 4] = [0.42, 0.68, 0.92, 1.0];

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
}

struct ChunkMesh {
    opaque: Option<GpuSubMesh>,
    cutout: Option<GpuSubMesh>,
    translucent: Option<GpuSubMesh>,
    offset_bind_group: wgpu::BindGroup,
}

pub struct Renderer {
    pub camera: Camera,
    pub fog_start: f32,
    pub fog_end: f32,
    registry: BlockRegistry,
    world: World,
    dirty_chunks: FxHashSet<ChunkPos>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    opaque_pipeline: wgpu::RenderPipeline,
    cutout_pipeline: wgpu::RenderPipeline,
    translucent_pipeline: wgpu::RenderPipeline,
    depth_view: wgpu::TextureView,
    camera_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    offset_bind_group_layout: wgpu::BindGroupLayout,
    chunk_meshes: FxHashMap<ChunkPos, ChunkMesh>,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Self {
        let registry = BlockRegistry::load_from_file(BLOCKS_JSON_PATH);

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

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default(), None)
            .await
            .expect("Failed to create GPU device");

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

        Self {
            camera,
            fog_start,
            fog_end,
            registry,
            world: World::new(),
            dirty_chunks: FxHashSet::default(),
            surface,
            device,
            queue,
            config,
            opaque_pipeline,
            cutout_pipeline,
            translucent_pipeline,
            depth_view,
            camera_buffer,
            bind_group,
            offset_bind_group_layout,
            chunk_meshes: FxHashMap::default(),
        }
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn mark_column_loaded(&mut self, cx: i32, cz: i32) {
        self.world.mark_column_loaded(cx, cz);
    }

    /// Stores incoming chunk data and queues it + loaded orthogonal neighbors for meshing.
    pub fn upload_chunk(&mut self, chunk: ChunkData) {
        let pos = chunk.pos;
        self.world.insert_chunk(chunk);
        self.dirty_chunks.insert(pos);

        for npos in neighbor_positions(pos) {
            if self.world.get_chunk(npos).is_some() {
                self.dirty_chunks.insert(npos);
            }
        }
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) {
        self.world.unload_chunk(pos);
        self.dirty_chunks.remove(&pos);
        self.chunk_meshes.remove(&pos);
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
                self.chunk_meshes.remove(&pos);
                continue;
            }

            if let Some(existing) = self.chunk_meshes.get_mut(&pos) {
                existing.opaque = opaque;
                existing.cutout = cutout;
                existing.translucent = translucent;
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

                self.chunk_meshes.insert(
                    pos,
                    ChunkMesh {
                        opaque,
                        cutout,
                        translucent,
                        offset_bind_group,
                    },
                );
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

    pub fn render(&mut self, ui: &mut UiOverlay) -> Result<(), wgpu::SurfaceError> {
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

        // Pass 1: 3D voxel world (opaque -> cutout -> back-to-front translucent)
        {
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
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_bind_group(0, &self.bind_group, &[]);

            // 1a. Opaque terrain (full early-Z)
            pass.set_pipeline(&self.opaque_pipeline);
            for &(mesh, _) in &visible {
                if let Some(sub) = &mesh.opaque {
                    draw_sub_mesh(&mut pass, &mesh.offset_bind_group, sub);
                }
            }

            // 1b. Cutout blocks (leaves, glass — alpha-tested with depth writes)
            pass.set_pipeline(&self.cutout_pipeline);
            for &(mesh, _) in &visible {
                if let Some(sub) = &mesh.cutout {
                    draw_sub_mesh(&mut pass, &mesh.offset_bind_group, sub);
                }
            }

            // 1c. Translucent blocks (water — back-to-front alpha blended)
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
                    }
                }
            }
        }

        // Pass 2: UI / HUD cover overlay on top of the 3D world
        ui.render_pass(&self.device, &self.queue, &mut encoder, &view);

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }
}

fn upload_sub_mesh(device: &wgpu::Device, bufs: &MeshBuffers) -> Option<GpuSubMesh> {
    if bufs.is_empty() {
        return None;
    }
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Chunk Vertex Buffer"),
        contents: bytemuck::cast_slice(&bufs.vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Chunk Index Buffer"),
        contents: bytemuck::cast_slice(&bufs.indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    Some(GpuSubMesh {
        vertex_buffer,
        index_buffer,
        num_indices: bufs.indices.len() as u32,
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
