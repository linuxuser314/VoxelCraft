mod player;
mod render;
mod ui;

use glam::Vec3;
use server::{ClientToServer, ServerHandle, ServerToClient, spawn_local_server};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};
use world::CHUNK_SIZE;

use player::PlayerController;
use render::Renderer;
use ui::{InputTarget, UiOverlay};

const SEED: u32 = 42;
const RENDER_DISTANCE: i32 = 16;
const MAX_CHUNKS_INGESTED_PER_FRAME: usize = 128;
const MAX_MESHES_PER_FRAME: usize = 48;

struct App {
    server: ServerHandle,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    ui: UiOverlay,
    player: PlayerController,
    last_title: String,
    last_frame: Instant,
    last_player_chunk: Option<(i32, i32)>,
}

impl App {
    fn new() -> Self {
        let ui = UiOverlay::new();
        let player = PlayerController::new(
            Vec3::new(8.0, 165.0, 26.0),
            -std::f32::consts::FRAC_PI_2,
            -0.35,
            ui.game_mode(),
        );
        Self {
            server: spawn_local_server(SEED),
            window: None,
            renderer: None,
            ui,
            player,
            last_title: String::new(),
            last_frame: Instant::now(),
            last_player_chunk: None,
        }
    }

    fn sync_ui_state(&mut self) {
        self.player.set_mode(self.ui.game_mode());
        self.player.set_hotbar_slot(self.ui.hotbar_slot());
    }

    fn refresh_window_title(&mut self) {
        let title = self.player.status_title();
        if title != self.last_title {
            if let Some(window) = self.window.as_ref() {
                window.set_title(&title);
            }
            self.last_title = title;
        }
    }

    fn sync_with_server(&mut self) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };

        let player_cx = (self.player.body.pos.x / CHUNK_SIZE as f32).floor() as i32;
        let player_cz = (self.player.body.pos.z / CHUNK_SIZE as f32).floor() as i32;

        if self.last_player_chunk != Some((player_cx, player_cz)) {
            self.last_player_chunk = Some((player_cx, player_cz));
            let _ = self.server.tx.send(ClientToServer::UpdatePlayerChunk {
                cx: player_cx,
                cz: player_cz,
                render_distance: RENDER_DISTANCE,
            });
        }

        let mut ingested = 0;
        while ingested < MAX_CHUNKS_INGESTED_PER_FRAME {
            match self.server.rx.try_recv() {
                Ok(ServerToClient::ChunkLoaded(chunk)) => {
                    renderer.upload_chunk(*chunk);
                    ingested += 1;
                }
                Ok(ServerToClient::ColumnLoaded { cx, cz }) => {
                    renderer.mark_column_loaded(cx, cz);
                }
                Ok(ServerToClient::ChunkUnloaded(pos)) => {
                    renderer.remove_chunk(pos);
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }

        renderer.flush_dirty_meshes(MAX_MESHES_PER_FRAME);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let initial_title = self.player.status_title();
            let attrs = Window::default_attributes()
                .with_title(initial_title.clone())
                .with_inner_size(winit::dpi::LogicalSize::new(1024.0, 640.0));
            let window = Arc::new(event_loop.create_window(attrs).unwrap());
            let mut renderer = pollster::block_on(Renderer::new(window.clone()));
            let view_dist = (RENDER_DISTANCE * CHUNK_SIZE as i32) as f32;
            renderer.fog_end = view_dist;
            renderer.fog_start = view_dist * 0.65;
            renderer.camera.z_far = view_dist + 64.0;
            self.player.sync_camera(&mut renderer.camera);
            self.window = Some(window);
            self.renderer = Some(renderer);
            self.last_title = initial_title;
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
            WindowEvent::Focused(false) => self.player.clear_keys(),
            WindowEvent::Resized(new_size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(new_size);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    let target = self.ui.handle_key(
                        code,
                        pressed,
                        event.repeat,
                        self.window.as_deref(),
                    );
                    self.sync_ui_state();
                    match target {
                        InputTarget::Game => self.player.set_key(code, pressed, event.repeat),
                        InputTarget::Ui => self.player.clear_keys(),
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                let _target = self
                    .ui
                    .handle_mouse_button(button, pressed, self.window.as_deref());
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let _target = self.ui.handle_mouse_wheel(delta);
                self.sync_ui_state();
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.1);
                self.last_frame = now;

                self.sync_with_server();
                self.sync_ui_state();

                if let Some(renderer) = self.renderer.as_mut() {
                    self.player.update(dt, renderer.world());
                    self.player.sync_camera(&mut renderer.camera);
                }

                self.refresh_window_title();

                if let Some(renderer) = self.renderer.as_mut() {
                    match renderer.render(&mut self.ui) {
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
            if let Some((mdx, mdy)) = self.ui.filter_mouse_motion(dx, dy) {
                self.player.handle_mouse_delta(mdx, mdy);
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
