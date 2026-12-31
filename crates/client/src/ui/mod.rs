use winit::event::{MouseButton, MouseScrollDelta};
use winit::keyboard::KeyCode;
use winit::window::{CursorGrabMode, Window};
use world::GameMode;

pub const HOTBAR_SLOTS: u8 = 9;
/// Accumulated vertical trackpad pixels needed to advance one hotbar slot on macOS.
const PIXEL_SCROLL_STEP: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputTarget {
    Game,
    Ui,
}

/// UI / Input "cover" layer sitting above the 3D world renderer.
/// Owns input focus routing (game vs. menus), exposes HUD-facing mode/hotbar state,
/// and provides the overlay render pass hook.
pub struct UiOverlay {
    cursor_locked: bool,
    menu_open: bool,
    game_mode: GameMode,
    /// 0-indexed hotbar slot (`0..=8` maps to item bar slots `1..=9`).
    hotbar_slot: u8,
    scroll_pixel_accum: f32,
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
            // Start in Creative so spawning at y=165 hovers safely until you double-tap Space or press M.
            game_mode: GameMode::Creative,
            // Slot index 1 = item bar 2 (1.0x full Spectator speed).
            hotbar_slot: 1,
            scroll_pixel_accum: 0.0,
        }
    }

    #[allow(dead_code)]
    pub fn is_cursor_locked(&self) -> bool {
        self.cursor_locked
    }

    pub fn game_mode(&self) -> GameMode {
        self.game_mode
    }

    /// Returns the 0-indexed active hotbar slot (`0..=8` for item bar `1..=9`).
    pub fn hotbar_slot(&self) -> u8 {
        self.hotbar_slot
    }

    pub fn handle_key(
        &mut self,
        code: KeyCode,
        pressed: bool,
        repeat: bool,
        window: Option<&Window>,
    ) -> InputTarget {
        if code == KeyCode::Escape && pressed && !repeat {
            self.set_cursor_locked(false, window);
            self.menu_open = true;
            return InputTarget::Ui;
        }

        if self.menu_open {
            return InputTarget::Ui;
        }

        if pressed && !repeat {
            match code {
                KeyCode::KeyM => {
                    self.game_mode = self.game_mode.cycle();
                }
                KeyCode::Digit1 => self.hotbar_slot = 0,
                KeyCode::Digit2 => self.hotbar_slot = 1,
                KeyCode::Digit3 => self.hotbar_slot = 2,
                KeyCode::Digit4 => self.hotbar_slot = 3,
                KeyCode::Digit5 => self.hotbar_slot = 4,
                KeyCode::Digit6 => self.hotbar_slot = 5,
                KeyCode::Digit7 => self.hotbar_slot = 6,
                KeyCode::Digit8 => self.hotbar_slot = 7,
                KeyCode::Digit9 => self.hotbar_slot = 8,
                _ => {}
            }
        }

        InputTarget::Game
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

    pub fn handle_mouse_wheel(&mut self, delta: MouseScrollDelta) -> InputTarget {
        if self.menu_open {
            return InputTarget::Ui;
        }

        let steps = match delta {
            MouseScrollDelta::LineDelta(_, y) => {
                self.scroll_pixel_accum = 0.0;
                if y > 0.0 {
                    y.ceil() as i32
                } else if y < 0.0 {
                    y.floor() as i32
                } else {
                    0
                }
            }
            MouseScrollDelta::PixelDelta(pos) => {
                self.scroll_pixel_accum += pos.y as f32;
                let whole = (self.scroll_pixel_accum / PIXEL_SCROLL_STEP).trunc() as i32;
                self.scroll_pixel_accum -= whole as f32 * PIXEL_SCROLL_STEP;
                whole
            }
        };

        if steps != 0 {
            self.step_hotbar(steps);
        }

        InputTarget::Game
    }

    fn step_hotbar(&mut self, steps: i32) {
        let cur = self.hotbar_slot as i32;
        let max_idx = (HOTBAR_SLOTS - 1) as i32;
        // WHY: Clamp in Spectator so scrolling past 32 b/s (slot 9) doesn't abruptly
        // wrap to 0.5x speed (slot 1); wrap normally in Creative/Survival.
        let next = if self.game_mode == GameMode::Spectator {
            (cur + steps).clamp(0, max_idx)
        } else {
            (cur + steps).rem_euclid(HOTBAR_SLOTS as i32)
        };
        self.hotbar_slot = next as u8;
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
