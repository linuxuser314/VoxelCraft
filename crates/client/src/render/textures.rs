#[cfg(not(target_arch = "wasm32"))]
use image::imageops;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use super::generated_assets::{ATLAS_LAYER_COUNT, ATLAS_TILE_SIZE, atlas_layer_rgba};

pub const TILE_SIZE: u32 = ATLAS_TILE_SIZE;
// KEEP: Legacy disk-loading directories retained for optional native fallback.
pub const TEXTURE_DIR: &str = "assets/textures/blocks";
pub const ITEM_TEXTURE_DIR: &str = "assets/textures/items";

pub struct BlockTextures {
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl BlockTextures {
    /// Uploads the in-memory `assetgen::build_atlas()` RGBA atlas into a mipmapped GPU `D2Array`
    /// with zero `std::fs` access.
    pub fn from_baked_atlas(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let (view, sampler) = upload_baked_texture_array(device, queue, "Block");
        Self { view, sampler }
    }

    /// Loads 16x16 PNG block textures listed by `BlockRegistry` from `assets/textures/blocks/`
    /// and packs them into a mipmapped GPU `D2Array`. Never creates or modifies files on disk.
    #[cfg(not(target_arch = "wasm32"))]
    #[allow(dead_code)]
    pub fn load(device: &wgpu::Device, queue: &wgpu::Queue, texture_files: &[String]) -> Self {
        let (view, sampler) = load_texture_array(
            device,
            queue,
            Path::new(TEXTURE_DIR),
            "Block",
            texture_files,
        );
        Self { view, sampler }
    }
}

pub struct ItemTextures {
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl ItemTextures {
    /// Uploads the baked `.rodata` RGBA atlas into a mipmapped GPU `D2Array` with zero `std::fs` access.
    #[allow(dead_code)]
    pub fn from_baked_atlas(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let (view, sampler) = upload_baked_texture_array(device, queue, "Item");
        Self { view, sampler }
    }

    /// Loads 16x16 PNG item textures listed by `ItemRegistry` from `assets/textures/items/`
    /// and packs them into a mipmapped GPU `D2Array`. Never creates or modifies files on disk.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(device: &wgpu::Device, queue: &wgpu::Queue, texture_files: &[String]) -> Self {
        if texture_files.is_empty() {
            return Self::from_baked_atlas(device, queue);
        }
        let (view, sampler) = load_texture_array(
            device,
            queue,
            Path::new(ITEM_TEXTURE_DIR),
            "Item",
            texture_files,
        );
        Self { view, sampler }
    }
}

fn upload_baked_texture_array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label_prefix: &str,
) -> (wgpu::TextureView, wgpu::Sampler) {
    // WHY: Upload all baked layers (blocks + items) so global `ITEM_ROM::texture_layer`
    // and `RENDER_LUT::face_textures` indices map 1:1 without offset remapping.
    let num_layers = ATLAS_LAYER_COUNT.max(2);
    let mip_level_count = TILE_SIZE.ilog2() + 1;

    let tex_label = format!("{label_prefix} Baked Texture Array");
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&tex_label),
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

    for layer_idx in 0..num_layers {
        let mut pixels = atlas_layer_rgba(layer_idx as u16)
            .map(|slice| slice.to_vec())
            .unwrap_or_else(missing_texture_tile);
        write_layer_mipchain(queue, &texture, layer_idx, mip_level_count, &mut pixels);
    }

    create_array_view_and_sampler(device, &texture, label_prefix)
}

fn write_layer_mipchain(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    layer_idx: u32,
    mip_level_count: u32,
    pixels: &mut Vec<u8>,
) {
    let mut w = TILE_SIZE;
    let mut h = TILE_SIZE;
    for mip in 0..mip_level_count {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: mip,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer_idx,
                },
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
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
            let (next_pixels, next_w, next_h) = downsample_srgb_2x(pixels, w, h);
            *pixels = next_pixels;
            w = next_w;
            h = next_h;
        }
    }
}

fn create_array_view_and_sampler(
    device: &wgpu::Device,
    texture: &wgpu::Texture,
    label_prefix: &str,
) -> (wgpu::TextureView, wgpu::Sampler) {
    let view_label = format!("{label_prefix} Texture Array View");
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some(&view_label),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });

    let sampler_label = format!("{label_prefix} Texture Sampler");
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(&sampler_label),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    (view, sampler)
}

#[cfg(not(target_arch = "wasm32"))]
fn load_texture_array(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    dir: &Path,
    label_prefix: &str,
    texture_files: &[String],
) -> (wgpu::TextureView, wgpu::Sampler) {
    // WHY: Keep at least 2 array layers so D2Array views remain valid on all GPU backends
    // even if a registry references 0 or 1 texture.
    let num_layers = (texture_files.len() as u32).max(2);
    let mip_level_count = TILE_SIZE.ilog2() + 1;

    let tex_label = format!("{label_prefix} Texture Array");
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(&tex_label),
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

    for (layer_idx, file_name) in texture_files.iter().enumerate() {
        let path = dir.join(file_name);
        let mut pixels = load_tile(&path);
        write_layer_mipchain(
            queue,
            &texture,
            layer_idx as u32,
            mip_level_count,
            &mut pixels,
        );
    }

    create_array_view_and_sampler(device, &texture, label_prefix)
}

#[cfg(not(target_arch = "wasm32"))]
fn load_tile(path: &Path) -> Vec<u8> {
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
                "Warning: missing or unreadable texture '{}' ({e}) — using in-memory placeholder",
                path.display()
            );
            missing_texture_tile()
        }
    }
}

/// In-memory magenta/black checkerboard used when a PNG referenced in `blocks.json` is missing.
fn missing_texture_tile() -> Vec<u8> {
    let mut pixels = vec![0u8; (TILE_SIZE * TILE_SIZE * 4) as usize];
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let magenta = ((x / 4) + (y / 4)) % 2 == 0;
            let rgba = if magenta {
                [248, 0, 248, 255]
            } else {
                [20, 20, 20, 255]
            };
            let i = ((y * TILE_SIZE + x) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&rgba);
        }
    }
    pixels
}

/// Alpha-weighted 2x sRGB downsample so transparent pixels don't bleed dark edges into cutouts.
fn downsample_srgb_2x(src: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let dst_w = (width / 2).max(1);
    let dst_h = (height / 2).max(1);
    let mut dst = vec![0u8; (dst_w * dst_h * 4) as usize];

    for y in 0..dst_h {
        for x in 0..dst_w {
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a_sum = 0.0f32;
            let mut weight_sum = 0.0f32;

            for oy in 0..2 {
                for ox in 0..2 {
                    let sx = (x * 2 + ox).min(width - 1);
                    let sy = (y * 2 + oy).min(height - 1);
                    let idx = ((sy * width + sx) * 4) as usize;
                    let alpha = src[idx + 3] as f32 / 255.0;
                    r += srgb_to_linear(src[idx]) * alpha;
                    g += srgb_to_linear(src[idx + 1]) * alpha;
                    b += srgb_to_linear(src[idx + 2]) * alpha;
                    weight_sum += alpha;
                    a_sum += src[idx + 3] as f32;
                }
            }

            let out = ((y * dst_w + x) * 4) as usize;
            if weight_sum > 0.0 {
                dst[out] = linear_to_srgb(r / weight_sum);
                dst[out + 1] = linear_to_srgb(g / weight_sum);
                dst[out + 2] = linear_to_srgb(b / weight_sum);
            } else {
                dst[out] = 0;
                dst[out + 1] = 0;
                dst[out + 2] = 0;
            }
            dst[out + 3] = (a_sum * 0.25).round().clamp(0.0, 255.0) as u8;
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
