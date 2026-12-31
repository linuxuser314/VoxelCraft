mod camera;
mod chunk;
mod renderer;

use winit::event::{ElementState, MouseButton};
use winit::keyboard::KeyCode;
use std::sync::Arc;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

use chunk::World;
use renderer::Renderer;

struct App {
    world: World,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    last_frame: Instant,
    cursor_locked: bool,
}

impl App {
    fn new() -> Self {
        let mut world = World::new();
        world.build_test_chunk();
        Self {
            world,
            window: None,
            renderer: None,
            last_frame: Instant::now(),
            cursor_locked: false,
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attrs = Window::default_attributes()
                .with_title("VoxelCraft - Milestone 1")
                .with_inner_size(winit::dpi::LogicalSize::new(1024.0, 640.0));
            let window = Arc::new(event_loop.create_window(attrs).unwrap());
            let renderer = pollster::block_on(Renderer::new(window.clone(), &self.world));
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
    if let winit::keyboard::PhysicalKey::Code(code) = event.physical_key {
        let pressed = event.state == winit::event::ElementState::Pressed;
        if code == KeyCode::Escape && pressed {
            self.cursor_locked = false;
            if let Some(window) = self.window.as_ref() {
                let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
                window.set_cursor_visible(true);
            }
        }
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.camera.set_key(code, pressed);
        }
    }
}
WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
    if !self.cursor_locked {
        self.cursor_locked = true;
        if let Some(window) = self.window.as_ref() {
            let _ = window
                .set_cursor_grab(winit::window::CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(winit::window::CursorGrabMode::Confined));
            window.set_cursor_visible(false);
        }
    }
}
            WindowEvent::RedrawRequested => {
                let now = std::time::Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.1);
                self.last_frame = now;
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.camera.update(dt);
                }
                if let Some(renderer) = self.renderer.as_mut() {
                renderer.camera.update(dt);
}

                if let Some(renderer) = self.renderer.as_mut() {
                    match renderer.render(dt) {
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
    // Inside ApplicationHandler::device_event
    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        if let winit::event::DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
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