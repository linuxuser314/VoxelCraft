use egui::{
    Color32, ColorImage, CornerRadius, Pos2, Rect, Stroke, StrokeKind, TextureHandle,
    TextureOptions,
};
use rustc_hash::FxHashMap;
use world::{BLOCK_AIR, BLOCK_ROM, BlockRegistry, ITEM_ROM, ItemKind, ItemRegistry};

use super::hud::draw_block_swatch;
use crate::render::generated_assets::{ATLAS_TILE_SIZE, atlas_layer_rgba};

#[derive(Clone, Debug)]
pub struct CatalogEntry {
    pub kind: ItemKind,
    pub raw_name: String,
    pub display_name: String,
}

/// Cached 16x16 pixel-art icons, display names, and ordered Creative catalog entries.
#[derive(Default)]
pub struct UiIcons {
    pub catalog: Vec<CatalogEntry>,
    // KEEP: Cached per-item max durability so HUD/container slots can render wear bars without passing &ItemRegistry.
    item_max_durability: FxHashMap<u16, u16>,
    block_textures: FxHashMap<u8, TextureHandle>,
    item_textures: FxHashMap<u16, TextureHandle>,
    block_names: FxHashMap<u8, String>,
    item_names: FxHashMap<u16, String>,
}

impl UiIcons {
    pub fn load(ctx: &egui::Context, _blocks: &BlockRegistry, _items: &ItemRegistry) -> Self {
        let mut catalog = Vec::with_capacity(BLOCK_ROM.len() + ITEM_ROM.len());
        let mut item_max_durability = FxHashMap::default();
        let mut block_textures = FxHashMap::default();
        let mut item_textures = FxHashMap::default();
        let mut block_names = FxHashMap::default();
        let mut item_names = FxHashMap::default();

        // WHY: `assets/` was removed; populate catalog and icons directly from `.rodata`
        // `BLOCK_ROM`/`ITEM_ROM` and the in-memory `assetgen::build_atlas()`.
        let tile_px = ATLAS_TILE_SIZE as usize;

        for entry in BLOCK_ROM.iter().skip(1) {
            let Ok(id) = u8::try_from(entry.id.0) else {
                continue;
            };
            if id == BLOCK_AIR {
                continue;
            }
            let display_name = format_display_name(entry.slug);
            block_names.insert(id, display_name.clone());
            catalog.push(CatalogEntry {
                kind: ItemKind::Block(id),
                raw_name: entry.slug.to_owned(),
                display_name,
            });

            // Index 4 is `+Z` (front/side/all in `RENDER_LUT`).
            if let Some(rgba) = atlas_layer_rgba(entry.face_textures[4]) {
                let color_image = ColorImage::from_rgba_unmultiplied([tile_px, tile_px], rgba);
                let handle = ctx.load_texture(
                    format!("ui_block_{id}"),
                    color_image,
                    TextureOptions::NEAREST,
                );
                block_textures.insert(id, handle);
            }
        }

        for entry in ITEM_ROM {
            let id = entry.id.0;
            let display_name = format_display_name(entry.slug);
            item_names.insert(id, display_name.clone());
            if entry.max_durability > 0 {
                item_max_durability.insert(id, entry.max_durability);
            }
            catalog.push(CatalogEntry {
                kind: ItemKind::Item(id),
                raw_name: entry.slug.to_owned(),
                display_name,
            });

            if let Some(rgba) = atlas_layer_rgba(entry.texture_layer) {
                let color_image = ColorImage::from_rgba_unmultiplied([tile_px, tile_px], rgba);
                let handle = ctx.load_texture(
                    format!("ui_item_{id}"),
                    color_image,
                    TextureOptions::NEAREST,
                );
                item_textures.insert(id, handle);
            }
        }

        Self {
            catalog,
            item_max_durability,
            block_textures,
            item_textures,
            block_names,
            item_names,
        }
    }

    /// Returns remaining durability fraction in `[0.0, 1.0]` for durable items, or `None` if non-durable.
    #[inline]
    pub fn durability_fraction(&self, stack: world::SlotStack) -> Option<f32> {
        let item_id = stack.kind.item_id()?;
        let &max_dur = self.item_max_durability.get(&item_id)?;
        if max_dur == 0 {
            return None;
        }
        // WIP: Replicate `WorldColdPools::durability` (or attach damage on `SlotDelta`)
        // so the client HUD can read exact wear instead of treating all stacks as full.
        if stack.is_damaged() {
            Some(1.0)
        } else {
            Some(1.0)
        }
    }

    pub fn display_name(&self, kind: ItemKind) -> &str {
        match kind {
            ItemKind::Block(id) => self
                .block_names
                .get(&id)
                .map(String::as_str)
                .unwrap_or("Unknown Block"),
            ItemKind::Item(id) => self
                .item_names
                .get(&id)
                .map(String::as_str)
                .unwrap_or("Unknown Item"),
        }
    }

    /// Paints a block or item icon into `rect`, falling back to a flat swatch if a PNG is missing.
    pub fn paint_kind(&self, painter: &egui::Painter, rect: Rect, kind: ItemKind, alpha: u8) {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);

        match kind {
            ItemKind::Block(id) => {
                if let Some(tex) = self.block_textures.get(&id) {
                    painter.image(tex.id(), rect, uv, tint);
                    painter.rect_stroke(
                        rect,
                        CornerRadius::ZERO,
                        Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(18, 18, 22, alpha / 2),
                        ),
                        StrokeKind::Inside,
                    );
                } else {
                    draw_block_swatch(painter, rect, id, alpha);
                }
            }
            ItemKind::Item(id) => {
                if let Some(tex) = self.item_textures.get(&id) {
                    painter.image(tex.id(), rect, uv, tint);
                } else {
                    // Fallback diamond badge when an item PNG is missing on disk.
                    painter.rect_filled(
                        rect.shrink(3.0),
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(120, 210, 235, alpha),
                    );
                    painter.rect_stroke(
                        rect.shrink(3.0),
                        CornerRadius::same(4),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(20, 26, 34, alpha)),
                        StrokeKind::Inside,
                    );
                }
            }
        }
    }
}

fn format_display_name(raw: &str) -> String {
    raw.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut word = String::with_capacity(part.len());
                    for c in first.to_uppercase() {
                        word.push(c);
                    }
                    word.push_str(chars.as_str());
                    word
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
