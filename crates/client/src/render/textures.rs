use image::{RgbaImage, imageops};
use std::fs;
use std::path::Path;

pub const TILE_SIZE: u32 = 16;
pub const TEXTURE_DIR: &str = "assets/block-textures";

/// Ordered to match `(block_id - 1)` tile indices:
/// 0 = stone, 1 = grass/dirt, 2 = wood planks, 3 = brick.
pub const BLOCK_TEXTURE_FILES: [&str; 4] = [
    "stone.png",
    "grass_dirt.png",
    "wood_planks.png",
    "brick.png",
];

pub struct BlockTextures {
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl BlockTextures {
    /// Loads 16x16 PNG block textures from `assets/block-textures/` (creating
    /// default procedural PNGs if missing) and packs them into a mipmapped GPU `D2Array`.
    pub fn load_or_create(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let dir = Path::new(TEXTURE_DIR);
        if let Err(e) = fs::create_dir_all(dir) {
            eprintln!("Warning: could not create {TEXTURE_DIR}: {e}");
        }

        let num_layers = BLOCK_TEXTURE_FILES.len() as u32;
        let mip_level_count = TILE_SIZE.ilog2() + 1;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Block Texture Array"),
            size: wgpu::Extent3d {
                width: TILE_SIZE,
                height: TILE_SIZE,
                depth_or_array_layers: num_layers,
            },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        for (layer_idx, file_name) in BLOCK_TEXTURE_FILES.iter().enumerate() {
            let path = dir.join(file_name);
            let mut pixels = load_or_generate_tile(&path, layer_idx as u32);
            let mut w = TILE_SIZE;
            let mut h = TILE_SIZE;

            for mip in 0..mip_level_count {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: mip,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: layer_idx as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &pixels,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * w),
                        rows_per_image: Some(h),
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );

                if mip + 1 < mip_level_count {
                    let (next_pixels, next_w, next_h) = downsample_srgb_2x(&pixels, w, h);
                    pixels = next_pixels;
                    w = next_w;
                    h = next_h;
                }
            }
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Block Texture Array View"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Block Texture Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self { view, sampler }
    }
}

fn load_or_generate_tile(path: &Path, tile_idx: u32) -> Vec<u8> {
    if !path.exists() {
        let generated = generate_default_tile(tile_idx);
        if let Some(img) = RgbaImage::from_raw(TILE_SIZE, TILE_SIZE, generated.clone()) {
            if let Err(e) = img.save(path) {
                eprintln!("Warning: failed to save default texture {}: {e}", path.display());
            }
        }
        return generated;
    }

    match image::open(path) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            if rgba.width() == TILE_SIZE && rgba.height() == TILE_SIZE {
                rgba.into_raw()
            } else {
                eprintln!(
                    "Info: resizing {} from {}x{} to {}x{}",
                    path.display(),
                    rgba.width(),
                    rgba.height(),
                    TILE_SIZE,
                    TILE_SIZE
                );
                imageops::resize(&rgba, TILE_SIZE, TILE_SIZE, imageops::FilterType::Nearest)
                    .into_raw()
            }
        }
        Err(e) => {
            eprintln!(
                "Warning: failed to load {} ({e}), falling back to procedural tile",
                path.display()
            );
            generate_default_tile(tile_idx)
        }
    }
}

fn generate_default_tile(tile_idx: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (TILE_SIZE * TILE_SIZE * 4) as usize];
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let n = ((x * 37 + y * 91 + x * y * 13) & 0xF) as i16 - 8;
            let rgba = match tile_idx {
                0 => clamp_rgb(125 + n, 128 + n, 132 + n), // Stone
                1 => {
                    if y < 4 {
                        clamp_rgb(76 + n, 158 + n, 68 + n) // Grass top strip
                    } else {
                        clamp_rgb(134 + n, 96 + n, 67 + n) // Dirt
                    }
                }
                2 => {
                    let seam = if y % 4 == 0 { -22 } else { 0 };
                    clamp_rgb(176 + n + seam, 134 + n + seam, 82 + n + seam) // Wood planks
                }
                _ => {
                    let row = y / 4;
                    let mortar = y % 4 == 0 || (x + (row % 2) * 4) % 8 == 0;
                    if mortar {
                        clamp_rgb(192, 188, 178)
                    } else {
                        clamp_rgb(168 + n, 72 + n / 2, 58 + n / 2)
                    }
                }
            };
            let i = ((y * TILE_SIZE + x) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&rgba);
        }
    }
    pixels
}

fn downsample_srgb_2x(src: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let dst_w = (width / 2).max(1);
    let dst_h = (height / 2).max(1);
    let mut dst = vec![0u8; (dst_w * dst_h * 4) as usize];

    for y in 0..dst_h {
        for x in 0..dst_w {
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;

            for oy in 0..2 {
                for ox in 0..2 {
                    let sx = (x * 2 + ox).min(width - 1);
                    let sy = (y * 2 + oy).min(height - 1);
                    let idx = ((sy * width + sx) * 4) as usize;
                    r += srgb_to_linear(src[idx]);
                    g += srgb_to_linear(src[idx + 1]);
                    b += srgb_to_linear(src[idx + 2]);
                    a += src[idx + 3] as f32;
                }
            }

            let out = ((y * dst_w + x) * 4) as usize;
            dst[out] = linear_to_srgb(r * 0.25);
            dst[out + 1] = linear_to_srgb(g * 0.25);
            dst[out + 2] = linear_to_srgb(b * 0.25);
            dst[out + 3] = (a * 0.25).round().clamp(0.0, 255.0) as u8;
        }
    }

    (dst, dst_w, dst_h)
}

fn srgb_to_linear(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let s = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn clamp_rgb(r: i16, g: i16, b: i16) -> [u8; 4] {
    [
        r.clamp(0, 255) as u8,
        g.clamp(0, 255) as u8,
        b.clamp(0, 255) as u8,
        255,
    ]
}
