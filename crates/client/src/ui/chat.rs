use egui::{
    Align2, Color32, CornerRadius, FontId, Id, LayerId, Margin, Order, Pos2, Rect, Stroke, Vec2,
};
use std::time::{Duration, Instant};

use super::{ActiveScreen, UiState};

const CHAT_FADE_AFTER: Duration = Duration::from_secs(8);
const CHAT_FADE_SPAN: f32 = 2.0;

/// Renders the bottom-left chat/command log (fading when closed) and active text prompt when open.
pub fn draw_chat_overlay(ctx: &egui::Context, state: &mut UiState) {
    let screen = ctx.screen_rect();
    let chat_open = state.active_screen == ActiveScreen::Chat;
    let now = Instant::now();
    let chat_w = (screen.width() * 0.44).clamp(320.0, 520.0);
    let bottom_anchor = screen.bottom() - 88.0;

    // 1. Recent chat history log
    let max_visible = if chat_open { 10 } else { 6 };
    let visible_msgs: Vec<(&str, bool, f32)> = state
        .chat_log
        .iter()
        .rev()
        .take(max_visible)
        .filter_map(|msg| {
            let alpha = if chat_open {
                1.0
            } else {
                let age = now.saturating_duration_since(msg.timestamp);
                if age < CHAT_FADE_AFTER {
                    1.0
                } else {
                    let over = (age - CHAT_FADE_AFTER).as_secs_f32();
                    (1.0 - over / CHAT_FADE_SPAN).clamp(0.0, 1.0)
                }
            };
            (alpha > 0.02).then_some((msg.text.as_str(), msg.is_command, alpha))
        })
        .collect();

    if !visible_msgs.is_empty() {
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("voxel_chat_log")));
        let font = FontId::monospace(12.5);
        let row_h = 18.0;
        let base_y = if chat_open {
            bottom_anchor - 34.0
        } else {
            bottom_anchor
        };

        for (i, (text, is_cmd, alpha)) in visible_msgs.iter().enumerate() {
            let y = base_y - (i as f32 + 1.0) * row_h;
            let rect = Rect::from_min_size(Pos2::new(12.0, y), Vec2::new(chat_w, row_h));
            painter.rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(12, 14, 18, (165.0 * alpha) as u8),
            );
            let color = if *is_cmd {
                Color32::from_rgba_unmultiplied(150, 225, 255, (255.0 * alpha) as u8)
            } else {
                Color32::from_rgba_unmultiplied(240, 240, 240, (255.0 * alpha) as u8)
            };
            painter.text(
                Pos2::new(rect.left() + 6.0, rect.center().y),
                Align2::LEFT_CENTER,
                *text,
                font.clone(),
                color,
            );
        }
    }

    // 2. Active command/chat input box
    if chat_open {
        let input_rect = Rect::from_min_size(
            Pos2::new(12.0, bottom_anchor - 28.0),
            Vec2::new(chat_w, 26.0),
        );
        egui::Area::new(Id::new("voxel_chat_input_area"))
            .order(Order::Foreground)
            .fixed_pos(input_rect.min)
            .show(ctx, |ui| {
                let frame = egui::Frame::default()
                    .fill(Color32::from_rgba_unmultiplied(10, 12, 16, 220))
                    .stroke(Stroke::new(1.5_f32, Color32::from_rgb(185, 195, 210)))
                    .inner_margin(Margin::symmetric(6, 4))
                    .corner_radius(CornerRadius::ZERO);

                frame.show(ui, |ui| {
                    ui.set_width(chat_w - 14.0);
                    let chat_id = Id::new("voxel_chat_text_edit");
                    let output = egui::TextEdit::singleline(&mut state.chat_input)
                        .id(chat_id)
                        .hint_text("Message or /command  (Enter to send, Esc to close)")
                        .desired_width(f32::INFINITY)
                        .frame(false)
                        .font(FontId::monospace(13.0))
                        .text_color(Color32::WHITE)
                        .show(ui);

                    if state.chat_focus_pending {
                        output.response.request_focus();
                        let mut edit_state = output.state;
                        let ccursor = egui::text::CCursor::new(state.chat_input.chars().count());
                        edit_state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(ccursor)));
                        edit_state.store(ui.ctx(), output.response.id);
                        state.chat_focus_pending = false;
                    }
                });
            });
    }
}
