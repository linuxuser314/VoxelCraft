mod camera;
mod chunk;
mod renderer;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

use chunk::{
    CHUNK_SIZE, ChunkPos, WORLD_HEIGHT_CHUNKS, World, generate_stone_chunk,
};
use renderer::Renderer;

const SEED: u32 = 42;
const RENDER_DISTANCE: i32 = 16; // 9x9 chunk columns around camera

struct App {
    world: World,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    last_frame: Instant,
    cursor_locked: bool,
    loaded_columns: HashSet<(i32, i32)>,
}

impl App {
    fn new() -> Self {
        Self {
            world: World::new(),
            window: None,
            renderer: None,
            last_frame: Instant::now(),
            cursor_locked: false,
            loaded_columns: HashSet::new(),
        }
    }

    fn stream_chunks(&mut self) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };

        let cam_cx = (renderer.camera.position.x / CHUNK_SIZE as f32).floor() as i32;
        let cam_cz = (renderer.camera.position.z / CHUNK_SIZE as f32).floor() as i32;

        let mut generated = 0;
        let max_columns_per_frame = 2;

        for dz in -RENDER_DISTANCE..=RENDER_DISTANCE {
            for dx in -RENDER_DISTANCE..=RENDER_DISTANCE {
                if generated >= max_columns_per_frame {
                    return;
                }
                let cx = cam_cx + dx;
                let cz = cam_cz + dz;

                if self.loaded_columns.insert((cx, cz)) {
                    for cy in 0..WORLD_HEIGHT_CHUNKS {
                        let pos = ChunkPos { x: cx, y: cy, z: cz };
                        if let Some(chunk) = generate_stone_chunk(pos, SEED) {
                            renderer.upload_chunk(&chunk);
                            self.world.insert_chunk(chunk);
                        } else {
                            self.world.mark_air_chunk(pos);
                        }
                    }
                    generated += 1;
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attrs = Window::default_attributes()
                .with_title("VoxelCraft - Milestone 2 (Streaming)")
                .with_inner_size(winit::dpi::LogicalSize::new(1024.0, 640.0));
            let window = Arc::new(event_loop.create_window(attrs).unwrap());
            let mut renderer = pollster::block_on(Renderer::new(window.clone(), &self.world));
            renderer.camera.position.y = 48.0; // Start above the taller terrain
            renderer.camera.speed = 24.0;      // Faster fly speed for larger world
            self.window = Some(window);
            self.renderer = Some(renderer);
            self.last_frame = Instant::now();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(new_size);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    if code == KeyCode::Escape && pressed {
                        self.cursor_locked = false;
                        if let Some(window) = self.window.as_ref() {
                            let _ = window.set_cursor_grab(CursorGrabMode::None);
                            window.set_cursor_visible(true);
                        }
                    }
                    if let Some(renderer) = self.renderer.as_mut() {
                        renderer.camera.set_key(code, pressed);
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if !self.cursor_locked {
                    self.cursor_locked = true;
                    if let Some(window) = self.window.as_ref() {
                        let _ = window
                            .set_cursor_grab(CursorGrabMode::Locked)
                            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
                        window.set_cursor_visible(false);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.1);
                self.last_frame = now;

                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.camera.update(dt);
                }

                self.stream_chunks();

                if let Some(renderer) = self.renderer.as_mut() {
                    match renderer.render() {
                        Ok(_) => {}
                        Err(wgpu::SurfaceError::Lost) => {
                            if let Some(window) = self.window.as_ref() {
                                renderer.resize(window.inner_size());
                            }
                        }
                        Err(wgpu::SurfaceError::OutOfMemory) => event_loop.exit(),
                        Err(e) => eprintln!("Render error: {e:?}"),
                    }
                }
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            if self.cursor_locked {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.camera.handle_mouse_delta(dx, dy);
                }
            }
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new();
    event_loop.run_app(&mut app).unwrap();
}