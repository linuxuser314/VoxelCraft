use glam::{Mat4, Vec3};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

pub struct Camera {
    pub position: Vec3,
    pub yaw: f32,   // radians
    pub pitch: f32, // radians
    pub fov_y: f32,
    pub aspect: f32,
    pub z_near: f32,
    pub z_far: f32,
    pub speed: f32,
    pub sensitivity: f32,
    pressed_keys: HashSet<KeyCode>,
}

impl Camera {
    pub fn new(aspect: f32) -> Self {
        Self {
            position: Vec3::new(8.0, 16.0, 26.0),
            yaw: -std::f32::consts::FRAC_PI_2, // Looking toward -Z
            pitch: -0.35,
            fov_y: 60.0_f32.to_radians(),
            aspect,
            z_near: 0.1,
            z_far: 500.0,
            speed: 12.0,
            sensitivity: 0.0025,
            pressed_keys: HashSet::new(),
        }
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize()
    }

    pub fn set_key(&mut self, key: KeyCode, pressed: bool) {
        if pressed {
            self.pressed_keys.insert(key);
        } else {
            self.pressed_keys.remove(&key);
        }
    }

    pub fn clear_keys(&mut self) {
        self.pressed_keys.clear();
    }

    pub fn handle_mouse_delta(&mut self, dx: f64, dy: f64) {
        self.yaw += dx as f32 * self.sensitivity;
        self.pitch = (self.pitch - dy as f32 * self.sensitivity).clamp(-1.54, 1.54);
    }

    pub fn update(&mut self, dt: f32) {
        let forward = self.forward();
        // Horizontal forward for Minecraft-style flat WASD movement
        let flat_forward = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
        let right = flat_forward.cross(Vec3::Y).normalize_or_zero();

        let mut velocity = Vec3::ZERO;
        if self.pressed_keys.contains(&KeyCode::KeyW) {
            velocity += flat_forward;
        }
        if self.pressed_keys.contains(&KeyCode::KeyS) {
            velocity -= flat_forward;
        }
        if self.pressed_keys.contains(&KeyCode::KeyD) {
            velocity += right;
        }
        if self.pressed_keys.contains(&KeyCode::KeyA) {
            velocity -= right;
        }
        if self.pressed_keys.contains(&KeyCode::Space) {
            velocity += Vec3::Y;
        }
        if self.pressed_keys.contains(&KeyCode::ShiftLeft) {
            velocity -= Vec3::Y;
        }

        if velocity.length_squared() > 0.0 {
            self.position += velocity.normalize() * self.speed * dt;
        }
    }

    pub fn build_view_proj(&self) -> Mat4 {
        let f = self.forward();
        let s = f.cross(Vec3::Y).normalize();
        let u = s.cross(f);

        let view = Mat4::from_cols(
            glam::Vec4::new(s.x, u.x, -f.x, 0.0),
            glam::Vec4::new(s.y, u.y, -f.y, 0.0),
            glam::Vec4::new(s.z, u.z, -f.z, 0.0),
            glam::Vec4::new(
                -s.dot(self.position),
                -u.dot(self.position),
                f.dot(self.position),
                1.0,
            ),
        );

        let tan_half_fov = (self.fov_y * 0.5).tan();
        let f_p = 1.0 / tan_half_fov;
        let nf = 1.0 / (self.z_near - self.z_far);
        let proj = Mat4::from_cols(
            glam::Vec4::new(f_p / self.aspect, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, f_p, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.0, self.z_far * nf, -1.0),
            glam::Vec4::new(0.0, 0.0, self.z_near * self.z_far * nf, 0.0),
        );

        proj * view
    }

    pub fn build_uniform(&self) -> [[f32; 4]; 4] {
        self.build_view_proj().to_cols_array_2d()
    }
}
