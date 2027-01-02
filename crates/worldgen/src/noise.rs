// -----------------------------------------------------------------------------
// Fast deterministic integer hashes & value / ridged noise (zero allocations)
// -----------------------------------------------------------------------------

#[inline(always)]
pub(super) fn hash2d_u32(x: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline(always)]
pub(super) fn hash3d_u32(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(2_246_822_519)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline(always)]
pub(super) fn u32_to_f32(h: u32) -> f32 {
    (h as f32) * (1.0 / u32::MAX as f32)
}

#[inline(always)]
pub(super) fn hash2d(x: i32, z: i32, seed: u32) -> f32 {
    u32_to_f32(hash2d_u32(x, z, seed))
}

#[inline(always)]
pub(super) fn hash3d(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    u32_to_f32(hash3d_u32(x, y, z, seed))
}

#[inline(always)]
pub(super) fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline(always)]
pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
}

#[inline(always)]
pub(super) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn value_noise_2d(x: f32, z: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let zi = z.floor() as i32;
    let xf = fade(x - xi as f32);
    let zf = fade(z - zi as f32);

    let n00 = hash2d(xi, zi, seed);
    let n10 = hash2d(xi + 1, zi, seed);
    let n01 = hash2d(xi, zi + 1, seed);
    let n11 = hash2d(xi + 1, zi + 1, seed);

    lerp(lerp(n00, n10, xf), lerp(n01, n11, xf), zf)
}

pub(super) fn value_noise_3d(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let zi = z.floor() as i32;
    let xf = fade(x - xi as f32);
    let yf = fade(y - yi as f32);
    let zf = fade(z - zi as f32);

    let c000 = hash3d(xi, yi, zi, seed);
    let c100 = hash3d(xi + 1, yi, zi, seed);
    let c010 = hash3d(xi, yi + 1, zi, seed);
    let c110 = hash3d(xi + 1, yi + 1, zi, seed);
    let c001 = hash3d(xi, yi, zi + 1, seed);
    let c101 = hash3d(xi + 1, yi, zi + 1, seed);
    let c011 = hash3d(xi, yi + 1, zi + 1, seed);
    let c111 = hash3d(xi + 1, yi + 1, zi + 1, seed);

    let x00 = lerp(c000, c100, xf);
    let x10 = lerp(c010, c110, xf);
    let x01 = lerp(c001, c101, xf);
    let x11 = lerp(c011, c111, xf);

    let y0 = lerp(x00, x10, yf);
    let y1 = lerp(x01, x11, yf);
    lerp(y0, y1, zf)
}

pub(super) fn fbm_2d(x: i32, z: i32, base_freq: f32, octaves: u32, seed: u32) -> f32 {
    let mut amp = 1.0;
    let mut freq = base_freq;
    let mut sum = 0.0;
    let mut norm = 0.0;

    for octave in 0..octaves {
        sum += value_noise_2d(
            x as f32 * freq,
            z as f32 * freq,
            seed.wrapping_add(octave.wrapping_mul(1013)),
        ) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }

    sum / norm
}

pub(super) fn ridged_2d(x: i32, z: i32, base_freq: f32, octaves: u32, seed: u32) -> f32 {
    let mut amp = 1.0;
    let mut freq = base_freq;
    let mut sum = 0.0;
    let mut norm = 0.0;

    for octave in 0..octaves {
        let n = value_noise_2d(
            x as f32 * freq,
            z as f32 * freq,
            seed.wrapping_add(octave.wrapping_mul(1597)),
        );
        let r = 1.0 - (2.0 * n - 1.0).abs();
        sum += (r * r) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }

    sum / norm
}

