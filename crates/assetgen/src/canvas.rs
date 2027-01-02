use image::{ImageFormat, RgbaImage};
use std::fs;
use std::path::Path;

pub const SIZE: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

pub const TRANSPARENT: Rgba = Rgba(0, 0, 0, 0);

impl Rgb {
    #[inline]
    pub const fn rgba(self, a: u8) -> Rgba {
        Rgba(self.0, self.1, self.2, a)
    }

    #[inline]
    pub const fn opaque(self) -> Rgba {
        Rgba(self.0, self.1, self.2, 255)
    }

    #[inline]
    pub const fn shift(self, delta: i16) -> Self {
        Self(
            clamp_u8(self.0 as i16 + delta),
            clamp_u8(self.1 as i16 + delta),
            clamp_u8(self.2 as i16 + delta),
        )
    }

    #[inline]
    pub const fn shift_rgb(self, dr: i16, dg: i16, db: i16) -> Self {
        Self(
            clamp_u8(self.0 as i16 + dr),
            clamp_u8(self.1 as i16 + dg),
            clamp_u8(self.2 as i16 + db),
        )
    }

    /// Blends `self` toward `other` using integer numerator/denominator in `[0, den]`.
    #[inline]
    pub const fn mix(self, other: Self, num: u16, den: u16) -> Self {
        let inv = den - num;
        Self(
            ((self.0 as u16 * inv + other.0 as u16 * num) / den) as u8,
            ((self.1 as u16 * inv + other.1 as u16 * num) / den) as u8,
            ((self.2 as u16 * inv + other.2 as u16 * num) / den) as u8,
        )
    }
}

#[inline]
pub const fn clamp_u8(v: i16) -> u8 {
    if v < 0 {
        0
    } else if v > 255 {
        255
    } else {
        v as u8
    }
}

/// Deterministic splitmix64 PRNG so every texture is reproducible across runs and platforms.
#[derive(Clone, Copy, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0xA076_1D64_78BD_642F,
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn range_i16(&mut self, lo: i16, hi: i16) -> i16 {
        debug_assert!(lo <= hi);
        let span = (hi as i32 - lo as i32 + 1) as u64;
        lo + (self.next_u64() % span) as i16
    }

    #[inline]
    pub fn range_usize(&mut self, lo: usize, hi_exclusive: usize) -> usize {
        debug_assert!(lo < hi_exclusive);
        lo + (self.next_u64() % (hi_exclusive - lo) as u64) as usize
    }

    #[inline]
    pub fn chance(&mut self, num: u32, den: u32) -> bool {
        (self.next_u64() % den as u64) < num as u64
    }
}

/// 16x16 RGBA pixel buffer with crisp pixel-art primitives.
// KEEP: Drawing helpers are consumed across Turn 2's modular block and item art generators.
#[allow(dead_code)]
#[derive(Clone)]
pub struct Canvas {
    pixels: [Rgba; SIZE * SIZE],
}

#[allow(dead_code)]
impl Canvas {
    pub const fn new(fill: Rgba) -> Self {
        Self {
            pixels: [fill; SIZE * SIZE],
        }
    }

    pub const fn transparent() -> Self {
        Self::new(TRANSPARENT)
    }

    pub fn noise(base: Rgb, spread: i16, seed: u64) -> Self {
        Self::noise_alpha(base, spread, 255, seed)
    }

    pub fn noise_alpha(base: Rgb, spread: i16, alpha: u8, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut c = Self::transparent();
        for y in 0..SIZE {
            for x in 0..SIZE {
                let d = rng.range_i16(-spread, spread);
                c.set(x, y, base.shift(d).rgba(alpha));
            }
        }
        c
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> Rgba {
        self.pixels[y * SIZE + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, color: Rgba) {
        if x < SIZE && y < SIZE {
            self.pixels[y * SIZE + x] = color;
        }
    }

    #[inline]
    pub fn set_i32(&mut self, x: i32, y: i32, color: Rgba) {
        if (0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y) {
            self.pixels[y as usize * SIZE + x as usize] = color;
        }
    }

    #[inline]
    pub fn set_rgb(&mut self, x: usize, y: usize, color: Rgb) {
        self.set(x, y, color.opaque());
    }

    /// Shifts an existing opaque pixel's brightness while keeping its alpha.
    pub fn shade(&mut self, x: usize, y: usize, delta: i16) {
        if x < SIZE && y < SIZE {
            let p = self.pixels[y * SIZE + x];
            if p.3 > 0 {
                self.pixels[y * SIZE + x] = Rgb(p.0, p.1, p.2).shift(delta).rgba(p.3);
            }
        }
    }

    pub fn fill_rect(&mut self, x0: usize, y0: usize, w: usize, h: usize, color: Rgba) {
        for y in y0..(y0 + h).min(SIZE) {
            for x in x0..(x0 + w).min(SIZE) {
                self.set(x, y, color);
            }
        }
    }

    pub fn stroke_rect(&mut self, x0: usize, y0: usize, w: usize, h: usize, color: Rgba) {
        if w == 0 || h == 0 {
            return;
        }
        let x1 = (x0 + w - 1).min(SIZE - 1);
        let y1 = (y0 + h - 1).min(SIZE - 1);
        for x in x0..=x1 {
            self.set(x, y0, color);
            self.set(x, y1, color);
        }
        for y in y0..=y1 {
            self.set(x0, y, color);
            self.set(x1, y, color);
        }
    }

    pub fn hline(&mut self, x0: usize, x1_inclusive: usize, y: usize, color: Rgba) {
        for x in x0..=x1_inclusive.min(SIZE - 1) {
            self.set(x, y, color);
        }
    }

    pub fn vline(&mut self, x: usize, y0: usize, y1_inclusive: usize, color: Rgba) {
        for y in y0..=y1_inclusive.min(SIZE - 1) {
            self.set(x, y, color);
        }
    }

    /// Subtle top/left highlight and bottom/right shadow bevel for metallic or framed blocks.
    pub fn bevel(&mut self, inset: usize, highlight: i16, shadow: i16) {
        let lo = inset;
        let hi = SIZE - 1 - inset;
        if lo >= hi {
            return;
        }
        for x in lo..=hi {
            self.shade(x, lo, highlight);
            self.shade(x, hi, shadow);
        }
        for y in (lo + 1)..hi {
            self.shade(lo, y, highlight);
            self.shade(hi, y, shadow);
        }
    }

    /// Paints a compact 16-row ASCII sprite mask where each byte maps via `palette`.
    /// Spaces and `.` are left untouched so masks layer cleanly over backgrounds.
    pub fn stamp(&mut self, rows: &[&str; SIZE], mut palette: impl FnMut(u8) -> Option<Rgba>) {
        for (y, row) in rows.iter().enumerate() {
            for (x, &ch) in row.as_bytes().iter().take(SIZE).enumerate() {
                if ch == b' ' || ch == b'.' {
                    continue;
                }
                if let Some(color) = palette(ch) {
                    self.set(x, y, color);
                }
            }
        }
    }

    /// Adds a 1px dark silhouette outline around transparent-adjacent opaque pixels for crisp item sprites.
    pub fn outline_transparent(&mut self, outline: Rgba) {
        let src = self.pixels;
        for y in 0..SIZE {
            for x in 0..SIZE {
                if src[y * SIZE + x].3 != 0 {
                    continue;
                }
                let touches = (x > 0 && src[y * SIZE + (x - 1)].3 > 0)
                    || (x + 1 < SIZE && src[y * SIZE + (x + 1)].3 > 0)
                    || (y > 0 && src[(y - 1) * SIZE + x].3 > 0)
                    || (y + 1 < SIZE && src[(y + 1) * SIZE + x].3 > 0);
                if touches {
                    self.set(x, y, outline);
                }
            }
        }
    }

    /// Appends raw 16x16 RGBA bytes (`1024` bytes) in row-major order to `out`.
    #[inline]
    pub fn write_rgba_bytes(&self, out: &mut Vec<u8>) {
        out.reserve(SIZE * SIZE * 4);
        for p in self.pixels {
            out.extend_from_slice(&[p.0, p.1, p.2, p.3]);
        }
    }

    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
        }
        let mut raw = Vec::with_capacity(SIZE * SIZE * 4);
        self.write_rgba_bytes(&mut raw);
        let img = RgbaImage::from_raw(SIZE as u32, SIZE as u32, raw)
            .ok_or_else(|| "failed to construct 16x16 RgbaImage".to_owned())?;
        img.save_with_format(path, ImageFormat::Png)
            .map_err(|e| format!("failed to write '{}': {e}", path.display()))
    }
}
