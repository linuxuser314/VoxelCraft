use winit::event::MouseButton;
use winit::keyboard::KeyCode;
use winit::window::{CursorGrabMode, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputTarget {
    Game,
    Ui,
}

/// UI / Input "cover" layer sitting above the 3D world renderer.
/// Owns input focus routing (game vs. menus) and exposes the overlay render hook.
pub struct UiOverlay {
    cursor_locked: bool,
    menu_open: bool,
}

impl Default for UiOverlay {
    fn default() -> Self {
        Self::new()
    }
}

impl UiOverlay {
    pub fn new() -> Self {
        Self {
            cursor_locked: false,
            menu_open: false,
        }
    }

    pub fn is_cursor_locked(&self) -> bool {
        self.cursor_locked
    }

    pub fn handle_key(
        &mut self,
        code: KeyCode,
        pressed: bool,
        window: Option<&Window>,
    ) -> InputTarget {
        if code == KeyCode::Escape && pressed {
            self.set_cursor_locked(false, window);
            self.menu_open = true;
            return InputTarget::Ui;
        }

        if self.menu_open {
            InputTarget::Ui
        } else {
            InputTarget::Game
        }
    }

    pub fn handle_mouse_button(
        &mut self,
        button: MouseButton,
        pressed: bool,
        window: Option<&Window>,
    ) -> InputTarget {
        if button == MouseButton::Left && pressed && !self.cursor_locked {
            self.menu_open = false;
            self.set_cursor_locked(true, window);
            return InputTarget::Ui;
        }

        if self.menu_open {
            InputTarget::Ui
        } else {
            InputTarget::Game
        }
    }

    pub fn filter_mouse_motion(&self, dx: f64, dy: f64) -> Option<(f64, f64)> {
        if self.cursor_locked && !self.menu_open {
            Some((dx, dy))
        } else {
            None
        }
    }

    /// Second render pass hook (no depth test) for HUD, crosshair, inventory, and menus.
    pub fn render_pass(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        _surface_view: &wgpu::TextureView,
    ) {
        // Stub: ready for a 2D HUD / egui overlay pass on top of the 3D world.
    }

    fn set_cursor_locked(&mut self, locked: bool, window: Option<&Window>) {
        self.cursor_locked = locked;
        if let Some(window) = window {
            if locked {
                let _ = window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
                window.set_cursor_visible(false);
            } else {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                window.set_cursor_visible(true);
            }
        }
    }
}
