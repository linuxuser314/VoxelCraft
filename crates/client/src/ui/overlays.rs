use egui::{Align2, Color32, CornerRadius, FontId, Id, LayerId, Margin, Order, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};
use std::time::{Duration, Instant};
use world::{BLOCK_AIR, CHUNK_SIZE};

use super::hud::draw_block_swatch;
use super::{ActiveScreen, UiState};
use crate::telemetry::{DebugMetrics, cardinal_from_yaw, format_bytes};

const CHAT_FADE_AFTER: Duration = Duration::from_secs(8);
const CHAT_FADE_SPAN: f32 = 2.0;

pub struct OverlayActions {
    pub resume_game: bool,
    pub quit_game: bool,
}

impl Default for OverlayActions {
    fn default() -> Self {
        Self {
            resume_game: false,
            quit_game: false,
        }
    }
}

/// Compact two-column `F3` debug overlay designed to fit cleanly inside 1024x640 with zero scrolling.
pub fn draw_debug_overlay(ctx: &egui::Context, state: &UiState, m: &DebugMetrics) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("voxel_f3_layer")));
    let font = FontId::monospace(12.0);
    let line_h = 16.5;
    let pad_x = 5.0;
    let margin = 8.0;

    let bx = m.player_pos.x.floor() as i32;
    let by = m.player_pos.y.floor() as i32;
    let bz = m.player_pos.z.floor() as i32;
    let cx = bx.div_euclid(CHUNK_SIZE as i32);
    let cy = by.div_euclid(CHUNK_SIZE as i32);
    let cz = bz.div_euclid(CHUNK_SIZE as i32);
    let lx = bx.rem_euclid(CHUNK_SIZE as i32);
    let ly = by.rem_euclid(CHUNK_SIZE as i32);
    let lz = bz.rem_euclid(CHUNK_SIZE as i32);

    let (cardinal, axis) = cardinal_from_yaw(m.yaw);
    let yaw_deg = m.yaw.to_degrees().rem_euclid(360.0);
    let pitch_deg = m.pitch.to_degrees();
    let speed = m.player_vel.length();

    let rd_line = if state.pause_render_distance != m.active_render_distance {
        format!(
            "Render Dist: {} chunks  (Pause UI: {} unwired)",
            m.active_render_distance, state.pause_render_distance
        )
    } else {
        format!("Render Dist: {} chunks", m.active_render_distance)
    };

    let target_line = match &m.target_block {
        Some(([tx, ty, tz], id, name)) => format!("Target: {} {} {}  ({} #{})", tx, ty, tz, name, id),
        None => "Target: none".to_owned(),
    };

    let left_lines = [
        "VoxelCraft 0.1.0  (wgpu 24 / egui 0.31)".to_owned(),
        format!(
            "FPS: {:5.1}  ({:.2} ms | min {:.1} / max {:.1})",
            m.fps, m.frame_ms, m.frame_ms_min, m.frame_ms_max
        ),
        format!(
            "Chunks: {} loaded | {} meshed | {} vis | {} dirty",
            m.render.loaded_chunks,
            m.render.meshed_chunks,
            m.render.visible_chunks,
            m.render.dirty_chunks
        ),
        format!(
            "Chunk Rate: {:.1} chunks/s  ({:.1} cols/s)",
            m.chunk_load_rate, m.column_load_rate
        ),
        rd_line,
        format!(
            "XYZ: {:.1} / {:.1} / {:.1}  (Block: {} {} {})",
            m.player_pos.x, m.player_pos.y, m.player_pos.z, bx, by, bz
        ),
        format!("Chunk: {} {} {}  (Local: {} {} {})", cx, cy, cz, lx, ly, lz),
        format!(
            "Facing: {} ({})  (Yaw {:.1}° / Pitch {:.1}°)",
            cardinal, axis, yaw_deg, pitch_deg
        ),
        format!(
            "Mode: {} | Fly: {} | Noclip: {} | Ground: {} | Water: {}",
            m.game_mode.label(),
            on_off(m.flying),
            on_off(m.noclip),
            on_off(m.on_ground),
            on_off(m.in_water)
        ),
        format!(
            "Speed: {:.2} b/s  |  Hotbar: {}/9 ({})",
            speed,
            m.hotbar_slot + 1,
            state.active_block_name
        ),
        target_line,
    ];

    let cpu_line = match (m.cpu_system_pct, m.cpu_cores_used) {
        (Some(pct), Some(cores)) => format!(
            "CPU: {:4.1}%  ({:.2} / {} cores)",
            pct, cores, m.cpu_core_count
        ),
        _ => format!("CPU: sampling...  ({} cores)", m.cpu_core_count),
    };

    let mem_line = match m.rss_bytes {
        Some(rss) => format!("Mem (RSS): {}", format_bytes(rss)),
        None => "Mem (RSS): unavailable".to_owned(),
    };

    let gpu_load_line = match m.render.gpu_pass_ms {
        Some(gpu_ms) if m.frame_ms > 0.0 => {
            let pct = (gpu_ms as f32 / m.frame_ms * 100.0).clamp(0.0, 100.0);
            format!("GPU Load: {:.2} ms  (~{:.0}% of frame)", gpu_ms, pct)
        }
        Some(gpu_ms) => format!("GPU Load: {:.2} ms", gpu_ms),
        None if m.render.gpu_timestamps_supported => "GPU Load: sampling...".to_owned(),
        None => "GPU Load: N/A (no timestamp query)".to_owned(),
    };

    let right_lines = [
        format!(
            "OS: {} / {}  ({} threads)",
            std::env::consts::OS,
            std::env::consts::ARCH,
            m.cpu_core_count
        ),
        cpu_line,
        mem_line,
        format!(
            "World Pool: {}  ({} chunks)",
            format_bytes(m.render.voxel_ram_bytes),
            m.render.loaded_chunks
        ),
        format!("GPU: {} ({})", m.render.adapter_name, m.render.backend_name),
        gpu_load_line,
        format!(
            "GPU Meshes: {} | {} draws | {:.1}k tris",
            format_bytes(m.render.gpu_mesh_bytes),
            m.render.draw_calls,
            m.render.triangles as f64 / 1000.0
        ),
        format!(
            "Display: {}x{} @ {:.1}x",
            m.window_size[0], m.window_size[1], m.scale_factor
        ),
    ];

    let bg = Color32::from_rgba_unmultiplied(18, 20, 26, 155);
    let fg = Color32::from_rgb(238, 240, 244);

    for (i, line) in left_lines.iter().enumerate() {
        let galley = painter.layout_no_wrap(line.clone(), font.clone(), fg);
        let y = screen.top() + margin + i as f32 * line_h;
        let rect = Rect::from_min_size(
            Pos2::new(screen.left() + margin, y),
            Vec2::new(galley.size().x + pad_x * 2.0, line_h - 1.0),
        );
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
        painter.galley(Pos2::new(rect.left() + pad_x, y + 1.0), galley, fg);
    }

    for (i, line) in right_lines.iter().enumerate() {
        let galley = painter.layout_no_wrap(line.clone(), font.clone(), fg);
        let y = screen.top() + margin + i as f32 * line_h;
        let w = galley.size().x + pad_x * 2.0;
        let rect = Rect::from_min_size(
            Pos2::new(screen.right() - margin - w, y),
            Vec2::new(w, line_h - 1.0),
        );
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
        painter.galley(Pos2::new(rect.left() + pad_x, y + 1.0), galley, fg);
    }
}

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
        let base_y = if chat_open { bottom_anchor - 34.0 } else { bottom_anchor };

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

/// Renders the `E` inventory mockup (visual layout only — no item interactions wired yet).
pub fn draw_inventory_overlay(ctx: &egui::Context, state: &UiState) -> OverlayActions {
    let mut actions = OverlayActions::default();
    draw_modal_backdrop(ctx, "voxel_inv_backdrop", 135);

    egui::Area::new(Id::new("voxel_inventory_panel"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let panel_frame = egui::Frame::default()
                .fill(Color32::from_rgb(198, 198, 198))
                .stroke(Stroke::new(2.5_f32, Color32::from_rgb(55, 55, 55)))
                .inner_margin(Margin::same(14))
                .corner_radius(CornerRadius::same(2));

            panel_frame.show(ui, |ui| {
                let slot_px = 34.0;
                let gap = 3.0;
                let grid_w = 9.0 * slot_px + 8.0 * gap;
                ui.set_min_width(grid_w);

                // Header bar
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Inventory ({})", state.game_mode.label()))
                            .color(Color32::from_rgb(45, 45, 45))
                            .strong()
                            .size(15.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close [E]").clicked() {
                            actions.resume_game = true;
                        }
                        ui.label(
                            RichText::new("WIP — visual only")
                                .color(Color32::from_rgb(95, 95, 95))
                                .size(11.5),
                        );
                    });
                });

                ui.add_space(8.0);

                // Top section: Armor column + Player preview box + 2x2 Crafting grid -> Output
                ui.horizontal(|ui| {
                    // 4 Armor slots
                    ui.vertical(|ui| {
                        for label in ["H", "C", "L", "B"] {
                            draw_inventory_slot(ui, slot_px, Some(label), BLOCK_AIR, false);
                            ui.add_space(gap);
                        }
                    });

                    ui.add_space(8.0);

                    // Dark player preview box
                    let (preview_rect, _) = ui.allocate_exact_size(
                        Vec2::new(82.0, 4.0 * slot_px + 3.0 * gap),
                        egui::Sense::hover(),
                    );
                    let p = ui.painter();
                    p.rect_filled(preview_rect, CornerRadius::ZERO, Color32::from_rgb(20, 20, 24));
                    p.rect_stroke(
                        preview_rect,
                        CornerRadius::ZERO,
                        Stroke::new(1.5_f32, Color32::from_rgb(70, 70, 76)),
                        StrokeKind::Inside,
                    );
                    p.text(
                        preview_rect.center(),
                        Align2::CENTER_CENTER,
                        "PLAYER",
                        FontId::monospace(11.5),
                        Color32::from_rgb(130, 136, 148),
                    );

                    ui.add_space(20.0);

                    // 2x2 Crafting + arrow + result slot
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Crafting")
                                .color(Color32::from_rgb(60, 60, 60))
                                .size(12.0),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    draw_inventory_slot(ui, slot_px, None, BLOCK_AIR, false);
                                    ui.add_space(gap);
                                    draw_inventory_slot(ui, slot_px, None, BLOCK_AIR, false);
                                });
                                ui.add_space(gap);
                                ui.horizontal(|ui| {
                                    draw_inventory_slot(ui, slot_px, None, BLOCK_AIR, false);
                                    ui.add_space(gap);
                                    draw_inventory_slot(ui, slot_px, None, BLOCK_AIR, false);
                                });
                            });
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("→")
                                    .color(Color32::from_rgb(65, 65, 65))
                                    .size(22.0)
                                    .strong(),
                            );
                            ui.add_space(10.0);
                            draw_inventory_slot(ui, slot_px, None, BLOCK_AIR, false);
                        });
                    });
                });

                ui.add_space(10.0);

                // Main 3x9 storage grid
                for _row in 0..3 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(gap);
                        for _col in 0..9 {
                            draw_inventory_slot(ui, slot_px, None, BLOCK_AIR, false);
                        }
                    });
                    ui.add_space(gap);
                }

                ui.add_space(8.0);

                // Bottom 1x9 hotbar mirror
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(gap);
                    for col in 0..9u8 {
                        let tag = format!("{}", col + 1);
                        draw_inventory_slot(
                            ui,
                            slot_px,
                            Some(&tag),
                            state.hotbar_blocks[col as usize],
                            col == state.hotbar_slot,
                        );
                    }
                });
            });
        });

    actions
}

fn draw_inventory_slot(
    ui: &mut egui::Ui,
    size: f32,
    tag: Option<&str>,
    block_id: u8,
    active: bool,
) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();

    let fill = if response.hovered() {
        Color32::from_rgb(162, 162, 168)
    } else {
        Color32::from_rgb(139, 139, 139)
    };
    p.rect_filled(rect, CornerRadius::ZERO, fill);

    // Classic Minecraft inset slot borders
    p.line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.5_f32, Color32::from_rgb(55, 55, 55)),
    );
    p.line_segment(
        [rect.left_top(), rect.left_bottom()],
        Stroke::new(1.5_f32, Color32::from_rgb(55, 55, 55)),
    );
    p.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.5_f32, Color32::from_rgb(245, 245, 245)),
    );
    p.line_segment(
        [rect.right_top(), rect.right_bottom()],
        Stroke::new(1.5_f32, Color32::from_rgb(245, 245, 245)),
    );

    if block_id != BLOCK_AIR {
        draw_block_swatch(p, rect.shrink(7.0), block_id, 245);
    }

    if active {
        p.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(2.0_f32, Color32::from_rgb(255, 255, 255)),
            StrokeKind::Inside,
        );
    }

    if let Some(t) = tag {
        p.text(
            Pos2::new(rect.left() + 4.0, rect.top() + 3.0),
            Align2::LEFT_TOP,
            t,
            FontId::monospace(10.0),
            Color32::from_rgb(80, 80, 84),
        );
    }
}

/// Renders the `Esc` pause screen with a UI-only render distance toggle (not wired to streaming yet).
pub fn draw_pause_overlay(ctx: &egui::Context, state: &mut UiState) -> OverlayActions {
    let mut actions = OverlayActions::default();
    draw_modal_backdrop(ctx, "voxel_pause_backdrop", 155);

    egui::Area::new(Id::new("voxel_pause_menu"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let frame = egui::Frame::default()
                .fill(Color32::from_rgba_unmultiplied(30, 32, 38, 238))
                .stroke(Stroke::new(2.0_f32, Color32::from_rgb(125, 130, 142)))
                .inner_margin(Margin::same(22))
                .corner_radius(CornerRadius::same(3));

            frame.show(ui, |ui| {
                ui.set_min_width(320.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Game Menu")
                            .color(Color32::WHITE)
                            .strong()
                            .size(20.0),
                    );
                    ui.add_space(14.0);

                    if ui
                        .add_sized([260.0, 34.0], egui::Button::new("Back to Game  [Esc]"))
                        .clicked()
                    {
                        actions.resume_game = true;
                    }

                    ui.add_space(16.0);
                    ui.separator();
                    ui.add_space(10.0);

                    ui.label(
                        RichText::new(format!(
                            "Render Distance: {} chunks",
                            state.pause_render_distance
                        ))
                        .color(Color32::from_rgb(235, 238, 245))
                        .strong()
                        .size(14.0),
                    );
                    ui.label(
                        RichText::new("UI preview only — not connected to world streaming yet")
                            .color(Color32::from_rgb(165, 172, 185))
                            .size(11.5),
                    );
                    ui.add_space(8.0);

                    ui.add(
                        egui::Slider::new(&mut state.pause_render_distance, 4..=64)
                            .show_value(false),
                    );
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for preset in [8, 16, 24, 32, 64] {
                            let selected = state.pause_render_distance == preset;
                            let btn = egui::Button::new(format!("{preset}")).selected(selected);
                            if ui.add_sized([46.0, 24.0], btn).clicked() {
                                state.pause_render_distance = preset;
                            }
                        }
                    });

                    ui.add_space(16.0);
                    ui.separator();
                    ui.add_space(12.0);

                    if ui
                        .add_sized([260.0, 32.0], egui::Button::new("Quit Game"))
                        .clicked()
                    {
                        actions.quit_game = true;
                    }
                });
            });
        });

    actions
}

fn draw_modal_backdrop(ctx: &egui::Context, id: &str, alpha: u8) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Middle, Id::new(id)));
    painter.rect_filled(
        screen,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(8, 10, 14, alpha),
    );
}

#[inline]
fn on_off(flag: bool) -> &'static str {
    if flag { "ON" } else { "OFF" }
}
