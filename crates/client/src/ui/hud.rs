use egui::{Align2, Color32, CornerRadius, FontId, LayerId, Order, Pos2, Rect, Stroke, StrokeKind, Vec2};
use world::GameMode;

use super::{HOTBAR_SLOTS, UiState};
use crate::telemetry::DebugMetrics;

const SLOT_SIZE: f32 = 38.0;
const SLOT_GAP: f32 = 2.0;
const HOTBAR_PAD: f32 = 3.0;

// 9x9 pixel-art heart ('.' empty, '#' border, 'R' red, 'r' shadow red, 'W' specular highlight)
const HEART_FULL: [&str; 9] = [
    ".##...##.",
    "#WR#.#RR#",
    "#WWR#RRR#",
    "#RRRRRRR#",
    "#RRRRRRr#",
    ".#RRRRr#.",
    "..#RRr#..",
    "...#r#...",
    "....#....",
];

// 9x9 pixel-art hunger shank ('.' empty, '#' border, 'M' meat, 'm' shadow meat, 'B' bone)
const HUNGER_FULL: [&str; 9] = [
    "....###..",
    "...#MMM#.",
    "..#MMmMM#",
    "..#MMMMm#",
    "..#MMmm#.",
    ".#B###...",
    "#BB#.....",
    "#B#......",
    ".#.......",
];

/// Paints the Minecraft-styled HUD directly onto a foreground layer (no interactive widgets):
/// crosshair, 9-slot hotbar, Survival hearts/hunger/XP bar, and unfocused capture prompt.
pub fn draw_hud(
    ctx: &egui::Context,
    state: &UiState,
    metrics: &DebugMetrics,
    show_crosshair: bool,
) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Middle, egui::Id::new("voxel_hud_layer")));

    if show_crosshair {
        draw_crosshair(&painter, screen.center());
    }

    // Subtle top-center hint when gameplay is active but the mouse isn't captured yet.
    if state.active_screen == super::ActiveScreen::None && !state.cursor_locked {
        let hint_text = "Click world to lock mouse  •  Esc: Pause  •  E: Inventory  •  T / /: Chat  •  F3: Debug";
        let font = FontId::proportional(12.5);
        let galley = painter.layout_no_wrap(hint_text.to_owned(), font, Color32::from_rgb(240, 240, 240));
        let box_size = galley.size() + Vec2::new(20.0, 10.0);
        let rect = Rect::from_center_size(
            Pos2::new(screen.center().x, screen.top() + 24.0),
            box_size,
        );
        painter.rect(
            rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(15, 15, 20, 175),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 55)),
            StrokeKind::Inside,
        );
        painter.galley(
            Pos2::new(rect.left() + 10.0, rect.top() + 5.0),
            galley,
            Color32::WHITE,
        );
    }

    let hotbar_w = HOTBAR_SLOTS as f32 * SLOT_SIZE
        + (HOTBAR_SLOTS - 1) as f32 * SLOT_GAP
        + HOTBAR_PAD * 2.0;
    let hotbar_h = SLOT_SIZE + HOTBAR_PAD * 2.0;
    let hotbar_rect = Rect::from_min_size(
        Pos2::new(
            (screen.center().x - hotbar_w * 0.5).round(),
            (screen.bottom() - hotbar_h - 10.0).round(),
        ),
        Vec2::new(hotbar_w, hotbar_h),
    );

    draw_hotbar(&painter, hotbar_rect, state.hotbar_slot, state.game_mode);

    match state.game_mode {
        GameMode::Survival => {
            draw_survival_bars(&painter, hotbar_rect, state);
        }
        GameMode::Spectator => {
            let label = format!("Spectator Speed: {:.1} b/s  (Scroll or 1-9)", metrics.spectator_speed);
            draw_shadowed_text(
                &painter,
                Pos2::new(hotbar_rect.center().x, hotbar_rect.top() - 12.0),
                Align2::CENTER_BOTTOM,
                &label,
                FontId::monospace(12.5),
                Color32::from_rgb(195, 235, 255),
            );
        }
        GameMode::Creative => {}
    }
}

fn draw_crosshair(painter: &egui::Painter, center: Pos2) {
    let cx = center.x.round();
    let cy = center.y.round();
    let arm = 8.0;
    let half_t = 1.0;

    let h_bar = Rect::from_min_max(
        Pos2::new(cx - arm, cy - half_t),
        Pos2::new(cx + arm, cy + half_t),
    );
    let v_bar = Rect::from_min_max(
        Pos2::new(cx - half_t, cy - arm),
        Pos2::new(cx + half_t, cy + arm),
    );

    // Dark 1px outline keeps the crosshair legible against bright sky and stone alike.
    let outline = Color32::from_rgba_unmultiplied(0, 0, 0, 170);
    let fill = Color32::from_rgba_unmultiplied(245, 245, 245, 235);
    painter.rect_filled(h_bar.expand(1.0), CornerRadius::ZERO, outline);
    painter.rect_filled(v_bar.expand(1.0), CornerRadius::ZERO, outline);
    painter.rect_filled(h_bar, CornerRadius::ZERO, fill);
    painter.rect_filled(v_bar, CornerRadius::ZERO, fill);
}

fn draw_hotbar(painter: &egui::Painter, bar: Rect, active_slot: u8, mode: GameMode) {
    let alpha = if mode == GameMode::Spectator { 140 } else { 215 };

    // Outer dark stone frame
    painter.rect_filled(
        bar,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(28, 28, 32, alpha),
    );
    painter.rect_stroke(
        bar,
        CornerRadius::ZERO,
        Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(12, 12, 15, alpha)),
        StrokeKind::Inside,
    );

    let mut active_rect = Rect::NOTHING;

    for idx in 0..HOTBAR_SLOTS {
        let x = bar.left() + HOTBAR_PAD + idx as f32 * (SLOT_SIZE + SLOT_GAP);
        let y = bar.top() + HOTBAR_PAD;
        let slot_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(SLOT_SIZE));

        if idx == active_slot {
            active_rect = slot_rect;
        }

        // Recessed Minecraft-style slot bevel
        painter.rect_filled(
            slot_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(72, 72, 78, alpha),
        );
        // Dark top/left inner shadow
        painter.line_segment(
            [slot_rect.left_top(), slot_rect.right_top()],
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(36, 36, 40, alpha)),
        );
        painter.line_segment(
            [slot_rect.left_top(), slot_rect.left_bottom()],
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(36, 36, 40, alpha)),
        );
        // Subtle light bottom/right rim
        painter.line_segment(
            [slot_rect.left_bottom(), slot_rect.right_bottom()],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(138, 138, 146, alpha)),
        );
        painter.line_segment(
            [slot_rect.right_top(), slot_rect.right_bottom()],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(138, 138, 146, alpha)),
        );

        // Slot number tag (1..=9)
        painter.text(
            Pos2::new(slot_rect.left() + 4.0, slot_rect.top() + 2.0),
            Align2::LEFT_TOP,
            format!("{}", idx + 1),
            FontId::monospace(10.0),
            Color32::from_rgba_unmultiplied(210, 210, 215, 165),
        );
    }

    // Double-bordered bright selection frame overlapping the active slot
    if active_rect != Rect::NOTHING {
        let sel = active_rect.expand(2.5);
        painter.rect_stroke(
            sel.expand(1.0),
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(15, 15, 18, 240)),
            StrokeKind::Outside,
        );
        painter.rect_stroke(
            sel,
            CornerRadius::ZERO,
            Stroke::new(2.5_f32, Color32::from_rgb(238, 238, 242)),
            StrokeKind::Inside,
        );
        painter.rect_stroke(
            sel.shrink(2.0),
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, Color32::from_rgb(145, 145, 155)),
            StrokeKind::Inside,
        );
    }
}

fn draw_survival_bars(painter: &egui::Painter, hotbar_rect: Rect, state: &UiState) {
    // 1. Experience bar directly above hotbar
    let xp_h = 9.0;
    let xp_rect = Rect::from_min_size(
        Pos2::new(hotbar_rect.left(), hotbar_rect.top() - xp_h - 6.0),
        Vec2::new(hotbar_rect.width(), xp_h),
    );

    painter.rect_filled(xp_rect, CornerRadius::ZERO, Color32::from_rgb(24, 34, 22));
    let fill_w = (xp_rect.width() - 2.0) * state.dummy_xp_progress.clamp(0.0, 1.0);
    if fill_w > 0.5 {
        let fill_rect = Rect::from_min_size(
            Pos2::new(xp_rect.left() + 1.0, xp_rect.top() + 1.0),
            Vec2::new(fill_w, xp_h - 2.0),
        );
        painter.rect_filled(fill_rect, CornerRadius::ZERO, Color32::from_rgb(122, 226, 62));
        // Subtle top highlight stripe
        painter.rect_filled(
            Rect::from_min_size(fill_rect.min, Vec2::new(fill_w, 2.0)),
            CornerRadius::ZERO,
            Color32::from_rgb(170, 248, 110),
        );
    }
    // 18 subtle segment ticks across the XP bar
    for seg in 1..18 {
        let x = xp_rect.left() + xp_rect.width() * (seg as f32 / 18.0);
        painter.line_segment(
            [Pos2::new(x, xp_rect.top() + 1.0), Pos2::new(x, xp_rect.bottom() - 1.0)],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(12, 18, 10, 130)),
        );
    }
    painter.rect_stroke(
        xp_rect,
        CornerRadius::ZERO,
        Stroke::new(1.5_f32, Color32::from_rgb(14, 16, 14)),
        StrokeKind::Inside,
    );

    // Centered outlined XP level number
    draw_outlined_text(
        painter,
        Pos2::new(xp_rect.center().x, xp_rect.top() - 1.0),
        Align2::CENTER_CENTER,
        &state.dummy_xp_level.to_string(),
        FontId::monospace(14.0),
        Color32::from_rgb(138, 255, 76),
    );

    // 2. Hearts (left side) & Hunger drumsticks (right side) above XP bar
    let pixel = 2.0; // 9x9 sprite -> 18x18 pt
    let icon_size = 9.0 * pixel;
    let icon_stride = 16.0;
    let icons_y = xp_rect.top() - icon_size - 6.0;

    let full_hearts = (state.dummy_health / 2).min(10);
    for i in 0..10 {
        let origin = Pos2::new(hotbar_rect.left() + i as f32 * icon_stride, icons_y);
        draw_pixel_sprite(painter, origin, pixel, &HEART_FULL, |ch| match ch {
            '#' => Some(Color32::from_rgb(20, 16, 18)),
            'R' if i < full_hearts => Some(Color32::from_rgb(228, 34, 34)),
            'r' if i < full_hearts => Some(Color32::from_rgb(168, 20, 26)),
            'W' if i < full_hearts => Some(Color32::from_rgb(255, 196, 196)),
            'R' | 'r' | 'W' => Some(Color32::from_rgba_unmultiplied(40, 36, 40, 190)),
            _ => None,
        });
    }

    let full_hunger = (state.dummy_hunger / 2).min(10);
    for i in 0..10 {
        // Drawn right-to-left like Minecraft so depletion drains inward.
        let right_idx = 9 - i;
        let origin = Pos2::new(
            hotbar_rect.right() - icon_size - i as f32 * icon_stride,
            icons_y,
        );
        draw_pixel_sprite(painter, origin, pixel, &HUNGER_FULL, |ch| match ch {
            '#' => Some(Color32::from_rgb(22, 16, 12)),
            'M' if right_idx < full_hunger => Some(Color32::from_rgb(196, 114, 58)),
            'm' if right_idx < full_hunger => Some(Color32::from_rgb(142, 74, 34)),
            'B' if right_idx < full_hunger => Some(Color32::from_rgb(236, 224, 198)),
            'M' | 'm' | 'B' => Some(Color32::from_rgba_unmultiplied(44, 38, 34, 190)),
            _ => None,
        });
    }
}

fn draw_pixel_sprite<F>(
    painter: &egui::Painter,
    origin: Pos2,
    pixel: f32,
    rows: &[&str; 9],
    palette: F,
) where
    F: Fn(char) -> Option<Color32>,
{
    for (ry, row) in rows.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            if let Some(color) = palette(ch) {
                let rect = Rect::from_min_size(
                    Pos2::new(origin.x + rx as f32 * pixel, origin.y + ry as f32 * pixel),
                    Vec2::splat(pixel),
                );
                painter.rect_filled(rect, CornerRadius::ZERO, color);
            }
        }
    }
}

pub fn draw_shadowed_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    painter.text(
        pos + Vec2::new(1.0, 1.0),
        align,
        text,
        font.clone(),
        Color32::from_rgba_unmultiplied(0, 0, 0, 210),
    );
    painter.text(pos, align, text, font, color);
}

fn draw_outlined_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let outline = Color32::from_rgb(12, 16, 10);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        painter.text(pos + Vec2::new(dx, dy), align, text, font.clone(), outline);
    }
    painter.text(pos, align, text, font, color);
}
