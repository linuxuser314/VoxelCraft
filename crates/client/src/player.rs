use glam::Vec3;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use winit::keyboard::KeyCode;
use world::{GameMode, MobBody, MobKind, MobMoveInput, World, step_mob_body};

use crate::render::camera::Camera;

pub const WALK_SPEED: f32 = 4.317;
pub const SPRINT_SPEED: f32 = 5.612;
pub const SNEAK_SPEED: f32 = 1.3;
pub const CREATIVE_FLY_SPEED: f32 = 10.9;
pub const CREATIVE_FLY_SPRINT_SPEED: f32 = 18.0;
pub const CREATIVE_FLY_VERTICAL_SPEED: f32 = 8.0;

/// Spectator speed anchors: slot 1 = 0.5x base, slot 2 = 1.0x base, slot 9 = 256.0 b/s.
pub const SPECTATOR_BASE_SPEED: f32 = 10.9;
pub const SPECTATOR_MAX_SPEED: f32 = 256.0;

const DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(280);
const MOUSE_SENSITIVITY: f32 = 0.0025;
const SNEAK_EYE_OFFSET: f32 = 0.30;

/// Client-side player controller binding user input and `Camera` to a shared `MobBody`.
pub struct PlayerController {
    pub body: MobBody,
    mode: GameMode,
    /// 0-indexed hotbar slot (`0..=8` maps to item bar `1..=9`).
    hotbar_slot: u8,
    fall_distance: f32,
    pressed_keys: HashSet<KeyCode>,
    last_space_tap: Option<Instant>,
}

impl PlayerController {
    pub fn new(spawn_feet: Vec3, yaw: f32, pitch: f32, initial_mode: GameMode) -> Self {
        let mut body = MobBody::new(MobKind::Player, spawn_feet);
        body.yaw = yaw;
        body.pitch = pitch;
        body.flying = initial_mode.allows_flight();
        body.noclip = !initial_mode.has_collision();

        Self {
            body,
            mode: initial_mode,
            hotbar_slot: 1,
            fall_distance: 0.0,
            pressed_keys: HashSet::new(),
            last_space_tap: None,
        }
    }

    pub fn set_mode(&mut self, mode: GameMode) {
        if self.mode == mode {
            return;
        }
        let prev = self.mode;
        self.mode = mode;
        self.last_space_tap = None;
        self.fall_distance = 0.0;
        self.body.noclip = !mode.has_collision();

        match mode {
            GameMode::Spectator => {
                self.body.flying = true;
                self.body.vel = Vec3::ZERO;
            }
            GameMode::Creative => {
                // Keep hovering if transitioning out of Spectator mid-air.
                if prev == GameMode::Spectator {
                    self.body.flying = true;
                    self.body.vel = Vec3::ZERO;
                }
            }
            GameMode::Survival => {
                self.body.flying = false;
            }
        }
    }

    pub fn set_hotbar_slot(&mut self, slot: u8) {
        self.hotbar_slot = slot.min(8);
    }

    /// Maps hotbar slot `0..=8` (item bar `1..=9`) to Spectator fly speed in blocks/sec.
    pub fn spectator_speed(&self) -> f32 {
        match self.hotbar_slot {
            0 => SPECTATOR_BASE_SPEED * 0.5,
            1 => SPECTATOR_BASE_SPEED,
            8 => SPECTATOR_MAX_SPEED,
            s => {
                let t = (s - 1) as f32 / 7.0;
                let ratio = SPECTATOR_MAX_SPEED / SPECTATOR_BASE_SPEED;
                SPECTATOR_BASE_SPEED * ratio.powf(t)
            }
        }
    }

    pub fn set_key(&mut self, key: KeyCode, pressed: bool, repeat: bool) {
        if pressed {
            self.pressed_keys.insert(key);
            if key == KeyCode::Space && !repeat && self.mode == GameMode::Creative {
                let now = Instant::now();
                if let Some(prev) = self.last_space_tap
                    && now.duration_since(prev) <= DOUBLE_TAP_WINDOW
                {
                    self.body.flying = !self.body.flying;
                    if self.body.flying && self.body.vel.y < 0.0 {
                        self.body.vel.y = 0.0;
                    }
                    self.last_space_tap = None;
                    return;
                }
                self.last_space_tap = Some(now);
            }
        } else {
            self.pressed_keys.remove(&key);
        }
    }

    pub fn is_sneaking(&self) -> bool {
        self.pressed_keys.contains(&KeyCode::ShiftLeft)
            || self.pressed_keys.contains(&KeyCode::ShiftRight)
    }

    pub fn clear_keys(&mut self) {
        self.pressed_keys.clear();
        self.last_space_tap = None;
    }

    pub fn handle_mouse_delta(&mut self, dx: f64, dy: f64) {
        self.body.yaw += dx as f32 * MOUSE_SENSITIVITY;
        self.body.pitch = (self.body.pitch - dy as f32 * MOUSE_SENSITIVITY).clamp(-1.54, 1.54);
    }

    /// Steps player movement physics and returns Survival fall damage in half-hearts on landing.
    pub fn update(&mut self, dt: f32, world: &World) -> u8 {
        let forward = self.body.forward();
        let flat_forward = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
        let right = flat_forward.cross(Vec3::Y).normalize_or_zero();

        let mut wish_dir = Vec3::ZERO;
        if self.pressed_keys.contains(&KeyCode::KeyW) {
            wish_dir += flat_forward;
        }
        if self.pressed_keys.contains(&KeyCode::KeyS) {
            wish_dir -= flat_forward;
        }
        if self.pressed_keys.contains(&KeyCode::KeyD) {
            wish_dir += right;
        }
        if self.pressed_keys.contains(&KeyCode::KeyA) {
            wish_dir -= right;
        }
        wish_dir = wish_dir.normalize_or_zero();

        let space = self.pressed_keys.contains(&KeyCode::Space);
        let shift = self.pressed_keys.contains(&KeyCode::ShiftLeft);
        let sprint = self.pressed_keys.contains(&KeyCode::ControlLeft);

        let vertical_axis = match (space, shift) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => 0.0,
        };

        let move_speed = match self.mode {
            GameMode::Spectator => self.spectator_speed(),
            GameMode::Creative if self.body.flying => {
                if sprint {
                    CREATIVE_FLY_SPRINT_SPEED
                } else {
                    CREATIVE_FLY_SPEED
                }
            }
            _ => {
                if shift {
                    SNEAK_SPEED
                } else if sprint {
                    SPRINT_SPEED
                } else {
                    WALK_SPEED
                }
            }
        };

        let input = MobMoveInput {
            wish_dir,
            move_speed,
            vertical_axis,
            jump: space,
            fly_vertical_speed: CREATIVE_FLY_VERTICAL_SPEED,
        };

        let prev_y = self.body.pos.y;
        let was_on_ground = self.body.on_ground;
        step_mob_body(&mut self.body, input, world, dt);

        if self.mode != GameMode::Survival
            || self.body.flying
            || self.body.noclip
            || self.body.in_water
        {
            self.fall_distance = 0.0;
            return 0;
        }

        if self.body.on_ground {
            let dmg = if !was_on_ground {
                (self.fall_distance - 3.0).floor().max(0.0) as u8
            } else {
                0
            };
            self.fall_distance = 0.0;
            return dmg;
        }

        let dy = self.body.pos.y - prev_y;
        if dy < 0.0 {
            self.fall_distance += -dy;
        } else if self.body.vel.y > 0.0 {
            self.fall_distance = 0.0;
        }
        0
    }

    pub fn sync_camera(&self, camera: &mut Camera) {
        let mut eye = self.body.eye_pos();
        let sneaking_grounded = !self.body.flying
            && !self.body.noclip
            && self.body.on_ground
            && self.pressed_keys.contains(&KeyCode::ShiftLeft);
        if sneaking_grounded {
            eye.y -= SNEAK_EYE_OFFSET;
        }

        camera.position = eye;
        camera.yaw = self.body.yaw;
        camera.pitch = self.body.pitch;
    }

    pub fn status_title(&self) -> String {
        let slot_num = self.hotbar_slot + 1;
        match self.mode {
            GameMode::Spectator => format!(
                "VoxelCraft - {} ({:.1} b/s) | Slot {}",
                self.mode.label(),
                self.spectator_speed(),
                slot_num
            ),
            GameMode::Creative => {
                let state = if self.body.flying { "Flying" } else { "Walk" };
                format!(
                    "VoxelCraft - {} ({}) | Slot {}",
                    self.mode.label(),
                    state,
                    slot_num
                )
            }
            GameMode::Survival => {
                format!("VoxelCraft - {} | Slot {}", self.mode.label(), slot_num)
            }
        }
    }
}
