use glam::{Mat4, Vec3, Vec4};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    /// Extracts the 6 normalized clip-space planes (Gribb-Hartmann method) for WGPU `[0, 1]` depth.
    pub fn from_view_proj(m: Mat4) -> Self {
        let r0 = m.row(0);
        let r1 = m.row(1);
        let r2 = m.row(2);
        let r3 = m.row(3);

        let mut planes = [
            r3 + r0, // Left
            r3 - r0, // Right
            r3 + r1, // Bottom
            r3 - r1, // Top
            r2,      // Near (0 <= z)
            r3 - r2, // Far  (z <= w)
        ];

        for p in &mut planes {
            let len = p.truncate().length();
            if len > 0.0 {
                *p /= len;
            }
        }

        Self { planes }
    }

    /// Returns true if the axis-aligned bounding box intersects or lies inside the frustum.
    #[inline]
    pub fn intersects_aabb(&self, min: Vec3, max: Vec3) -> bool {
        for p in &self.planes {
            let px = if p.x >= 0.0 { max.x } else { min.x };
            let py = if p.y >= 0.0 { max.y } else { min.y };
            let pz = if p.z >= 0.0 { max.z } else { min.z };
            if p.x * px + p.y * py + p.z * pz + p.w < 0.0 {
                return false;
            }
        }
        true
    }
}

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
            Vec4::new(s.x, u.x, -f.x, 0.0),
            Vec4::new(s.y, u.y, -f.y, 0.0),
            Vec4::new(s.z, u.z, -f.z, 0.0),
            Vec4::new(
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
            Vec4::new(f_p / self.aspect, 0.0, 0.0, 0.0),
            Vec4::new(0.0, f_p, 0.0, 0.0),
            Vec4::new(0.0, 0.0, self.z_far * nf, -1.0),
            Vec4::new(0.0, 0.0, self.z_near * self.z_far * nf, 0.0),
        );

        proj * view
    }
}
