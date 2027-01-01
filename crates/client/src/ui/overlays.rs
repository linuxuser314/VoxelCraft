use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Key, LayerId, Margin, Order, Pos2, Rect, RichText,
    Stroke, StrokeKind, Vec2,
};
use std::time::{Duration, Instant};
use world::{
    CHUNK_SIZE, ContainerSlot, CreativeCatalogAction, DragDistributeMode, GameMode, ItemKind,
    SlotClickAction, SlotStack, preview_container_drag_distribute, preview_drag_distribute,
};

use super::hud::draw_slot_stack;
use super::{ActiveScreen, CreativeTab, DragDistributeState, UiCommand, UiState};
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
            "Speed: {:.2} b/s  |  Hotbar: {}/9 ({})  |  XP: {}",
            speed,
            m.hotbar_slot + 1,
            if state.active_item_name.is_empty() {
                "empty"
            } else {
                &state.active_item_name
            },
            state.inventory.xp_total()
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

pub(super) struct DragFrameContext {
    pub pointer_pos: Option<Pos2>,
    pub primary_pressed: bool,
    pub secondary_pressed: bool,
    pub primary_down: bool,
    pub secondary_down: bool,
    pub shift_down: bool,
    /// Suppresses normal slot clicks & outside-panel drops while dragging or on the drag-release frame.
    pub suppress_clicks: bool,
    pub preview_slots: Vec<(ContainerSlot, SlotStack)>,
    pub preview_cursor_count: Option<u8>,
}

impl DragFrameContext {
    pub(super) fn preview_for(&self, target: ContainerSlot) -> Option<SlotStack> {
        self.preview_slots
            .iter()
            .find(|(slot, _)| *slot == target)
            .map(|(_, stack)| *stack)
    }
}

fn compute_drag_preview(
    state: &UiState,
    drag: &DragDistributeState,
    cur: SlotStack,
    max_stack: u8,
) -> (u8, Vec<(ContainerSlot, SlotStack)>) {
    if state.active_screen == ActiveScreen::Container {
        if let Some(container) = state.container.as_ref() {
            return preview_container_drag_distribute(
                drag.mode,
                cur,
                &drag.slots,
                &state.inventory,
                container,
                &state.smelting,
                max_stack,
            );
        }
    }
    preview_drag_distribute(
        drag.mode,
        cur,
        &drag.slots,
        &state.inventory,
        &state.crafting,
        max_stack,
    )
}

pub(super) fn begin_drag_frame(
    ctx: &egui::Context,
    state: &mut UiState,
    shift_down: bool,
) -> DragFrameContext {
    let (pointer_pos, primary_pressed, secondary_pressed, primary_down, secondary_down) =
        ctx.input(|i| {
            (
                i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()),
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
                i.pointer.primary_down(),
                i.pointer.secondary_down(),
            )
        });

    let mut suppress_clicks = false;
    let mut preview_slots = Vec::new();
    let mut preview_cursor_count = None;

    if let Some((drag_mode, drag_kind)) = state.drag_distribute.as_ref().map(|d| (d.mode, d.kind)) {
        let cursor_ok = state
            .inventory
            .cursor()
            .filter(|c| c.kind == drag_kind && c.count > 0);
        match cursor_ok {
            None => {
                state.drag_distribute = None;
            }
            Some(cur) => {
                let still_down = match drag_mode {
                    DragDistributeMode::EvenSplit => primary_down,
                    DragDistributeMode::SingleEach => secondary_down,
                };
                suppress_clicks = true;
                if !still_down {
                    if let Some(finished) = state.drag_distribute.take() {
                        if !finished.slots.is_empty() {
                            state.pending_commands.push(UiCommand::DragDistribute {
                                mode: finished.mode,
                                slots: finished.slots,
                            });
                        }
                    }
                } else {
                    let max_stack = state.max_stack(cur.kind);
                    if let Some(drag) = state.drag_distribute.as_ref() {
                        let (rem, preview) = compute_drag_preview(state, drag, cur, max_stack);
                        preview_slots = preview;
                        preview_cursor_count = Some(rem);
                    }
                }
            }
        }
    }

    DragFrameContext {
        pointer_pos,
        primary_pressed,
        secondary_pressed,
        primary_down,
        secondary_down,
        shift_down,
        suppress_clicks,
        preview_slots,
        preview_cursor_count,
    }
}

pub(super) fn update_drag_for_slot(
    state: &mut UiState,
    drag_ctx: &mut DragFrameContext,
    target: ContainerSlot,
    rect: Rect,
    current_stack: Option<SlotStack>,
) {
    // WHY: Use geometric hit-testing against `rect` rather than `Response::hovered()` so dragging
    // across adjacent slots still registers every hovered cell while the mouse button is held down.
    if !drag_ctx.pointer_pos.is_some_and(|p| rect.contains(p)) {
        return;
    }
    let Some(cur) = state.inventory.cursor() else {
        return;
    };
    if let ContainerSlot::Container(idx) = target {
        let allowed = state
            .container
            .as_ref()
            .is_some_and(|c| c.kind.can_accept_in_slot(idx as usize, cur.kind, &state.smelting));
        if !allowed {
            return;
        }
    }
    let max_stack = state.max_stack(cur.kind);
    let eligible = match current_stack {
        None => true,
        Some(s) => s.kind == cur.kind && s.count < max_stack,
    };
    if !eligible {
        return;
    }

    let mut updated_preview = false;
    if let Some(drag) = state.drag_distribute.as_mut() {
        if drag.kind == cur.kind
            && !drag.slots.contains(&target)
            && drag.slots.len() < cur.count as usize
        {
            drag.slots.push(target);
            updated_preview = true;
        }
    } else if !drag_ctx.shift_down && !drag_ctx.suppress_clicks {
        let start_mode = if drag_ctx.primary_pressed {
            Some(DragDistributeMode::EvenSplit)
        } else if drag_ctx.secondary_pressed {
            Some(DragDistributeMode::SingleEach)
        } else {
            None
        };
        if let Some(mode) = start_mode {
            state.drag_distribute = Some(DragDistributeState {
                mode,
                kind: cur.kind,
                slots: vec![target],
            });
            drag_ctx.suppress_clicks = true;
            updated_preview = true;
        }
    }

    if updated_preview {
        if let Some(drag) = state.drag_distribute.as_ref() {
            let (rem, preview) = compute_drag_preview(state, drag, cur, max_stack);
            drag_ctx.preview_slots = preview;
            drag_ctx.preview_cursor_count = Some(rem);
        }
    }
}

/// Renders the server-authoritative `E` inventory UI:
/// - Survival: 3x9 main storage + 1x9 hotbar + interactive 2x2 crafting grid.
/// - Creative: side-by-side Creative Catalog (left) + Player Inventory (right).
pub fn draw_inventory_overlay(ctx: &egui::Context, state: &mut UiState) -> OverlayActions {
    let mut actions = OverlayActions::default();
    draw_modal_backdrop(ctx, "voxel_inv_backdrop", 135);

    let shift_down = ctx.input(|i| i.modifiers.shift);
    let hotbar_swap_key = if ctx.wants_keyboard_input() {
        None
    } else {
        pressed_hotbar_key(ctx)
    };
    let mut drag_ctx = begin_drag_frame(ctx, state, shift_down);
    let mut hovered_tooltip: Option<(ItemKind, Option<u8>)> = None;

    let area_resp = egui::Area::new(Id::new("voxel_inventory_panel"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let panel_frame = egui::Frame::default()
                .fill(Color32::from_rgb(198, 198, 198))
                .stroke(Stroke::new(2.5_f32, Color32::from_rgb(55, 55, 55)))
                .inner_margin(Margin::same(14))
                .corner_radius(CornerRadius::same(2));

            panel_frame.show(ui, |ui| {
                let slot_px = 36.0;
                let gap = 3.0;
                let inv_w = 9.0 * slot_px + 8.0 * gap;
                let catalog_cols = 7usize;
                let catalog_w = catalog_cols as f32 * slot_px
                    + (catalog_cols - 1) as f32 * gap
                    + 18.0;
                let divider_w = 22.0;

                // WHY: Bound panel width explicitly so egui's Area + ScrollArea + right_to_left
                // header never enter a multi-frame horizontal growth loop that pushes panes off-screen.
                let panel_w = if state.game_mode == GameMode::Creative {
                    catalog_w + divider_w + inv_w
                } else {
                    inv_w
                };
                ui.set_width(panel_w);
                ui.set_max_width(panel_w);

                // Header bar
                ui.horizontal(|ui| {
                    let title = match state.game_mode {
                        GameMode::Creative => "Creative Catalog & Inventory",
                        GameMode::Survival => "Inventory (Survival)",
                        GameMode::Spectator => "Inventory (Spectator)",
                    };
                    ui.label(
                        RichText::new(title)
                            .color(Color32::from_rgb(40, 40, 44))
                            .strong()
                            .size(15.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close [E]").clicked() {
                            actions.resume_game = true;
                        }
                    });
                });

                ui.label(
                    RichText::new(
                        "LMB Drag: Split Even  •  RMB Drag: Place 1  •  Shift+LMB: Quick Move",
                    )
                    .color(Color32::from_rgb(80, 80, 86))
                    .size(10.5),
                );
                ui.add_space(8.0);

                if state.game_mode == GameMode::Creative {
                    // Side-by-side Creative Catalog (left) + Player Inventory (right)
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;

                        draw_creative_catalog_pane(
                            ui,
                            state,
                            catalog_cols,
                            catalog_w,
                            slot_px,
                            gap,
                            shift_down,
                            &mut hovered_tooltip,
                        );

                        // WHY: Allocate a fixed-height divider instead of `ui.separator()`, which
                        // otherwise stretches vertically to the full screen height inside an Area.
                        ui.add_space(10.0);
                        let (sep_rect, _) =
                            ui.allocate_exact_size(Vec2::new(2.0, 310.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            sep_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgb(138, 138, 144),
                        );
                        ui.add_space(10.0);

                        ui.allocate_ui_with_layout(
                            Vec2::new(inv_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.set_width(inv_w);
                                ui.set_max_width(inv_w);

                                ui.label(
                                    RichText::new("Player Inventory")
                                        .color(Color32::from_rgb(50, 50, 55))
                                        .strong()
                                        .size(13.0),
                                );
                                ui.add_space(6.0);
                                draw_player_storage_and_hotbar(
                                    ui,
                                    state,
                                    slot_px,
                                    gap,
                                    shift_down,
                                    hotbar_swap_key,
                                    &mut drag_ctx,
                                    &mut hovered_tooltip,
                                );

                                ui.add_space(10.0);

                                // Creative utilities: Trash cursor + Clear All
                                ui.horizontal(|ui| {
                                    let trash_btn = egui::Button::new(
                                        RichText::new("Trash Held").color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(148, 52, 52));
                                    if ui.add_sized([110.0, 26.0], trash_btn).clicked()
                                        && state.inventory.cursor().is_some()
                                    {
                                        state.pending_commands.push(UiCommand::CreativeCatalog(
                                            CreativeCatalogAction::TrashCursor,
                                        ));
                                    }

                                    ui.add_space(6.0);

                                    let clear_btn = egui::Button::new(
                                        RichText::new("Clear Inventory").color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(90, 92, 100));
                                    if ui.add_sized([120.0, 26.0], clear_btn).clicked() {
                                        state
                                            .pending_commands
                                            .push(UiCommand::CreativeClearInventory);
                                    }
                                });
                            },
                        );
                    });
                } else {
                    // Survival layout: Armor/Preview/2x2 Crafting + interactive 3x9 & 1x9
                    ui.horizontal(|ui| {
                        // WIP: Armor slots (display-only until armor equipment is implemented)
                        ui.vertical(|ui| {
                            for label in ["H", "C", "L", "B"] {
                                draw_placeholder_slot(ui, slot_px, Some(label));
                                ui.add_space(gap);
                            }
                        });

                        ui.add_space(8.0);

                        let (preview_rect, _) = ui.allocate_exact_size(
                            Vec2::new(82.0, 4.0 * slot_px + 3.0 * gap),
                            egui::Sense::hover(),
                        );
                        let p = ui.painter();
                        p.rect_filled(
                            preview_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgb(20, 20, 24),
                        );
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

                        ui.add_space(16.0);

                        // Interactive 2x2 Survival crafting grid + live output slot
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Crafting")
                                    .color(Color32::from_rgb(50, 50, 55))
                                    .strong()
                                    .size(12.5),
                            );
                            ui.add_space(6.0);
                            draw_crafting_matrix(
                                ui,
                                state,
                                2,
                                2,
                                slot_px,
                                gap,
                                shift_down,
                                hotbar_swap_key,
                                &mut drag_ctx,
                                &mut hovered_tooltip,
                            );
                        });
                    });

                    ui.add_space(10.0);

                    draw_player_storage_and_hotbar(
                        ui,
                        state,
                        slot_px,
                        gap,
                        shift_down,
                        hotbar_swap_key,
                        &mut drag_ctx,
                        &mut hovered_tooltip,
                    );
                }
            });
        });

    finish_container_overlay(ctx, state, area_resp.response.rect, hovered_tooltip, &drag_ctx);
    actions
}

/// Renders the server-authoritative 3x3 Crafting Table screen opened by right-clicking a crafting table.
pub fn draw_crafting_table_overlay(ctx: &egui::Context, state: &mut UiState) -> OverlayActions {
    let mut actions = OverlayActions::default();
    draw_modal_backdrop(ctx, "voxel_craft_backdrop", 135);

    let shift_down = ctx.input(|i| i.modifiers.shift);
    let hotbar_swap_key = if ctx.wants_keyboard_input() {
        None
    } else {
        pressed_hotbar_key(ctx)
    };
    let mut drag_ctx = begin_drag_frame(ctx, state, shift_down);
    let mut hovered_tooltip: Option<(ItemKind, Option<u8>)> = None;

    let area_resp = egui::Area::new(Id::new("voxel_crafting_table_panel"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let panel_frame = egui::Frame::default()
                .fill(Color32::from_rgb(198, 198, 198))
                .stroke(Stroke::new(2.5_f32, Color32::from_rgb(55, 55, 55)))
                .inner_margin(Margin::same(14))
                .corner_radius(CornerRadius::same(2));

            panel_frame.show(ui, |ui| {
                let slot_px = 36.0;
                let gap = 3.0;
                let grid_w = 9.0 * slot_px + 8.0 * gap;
                ui.set_width(grid_w);
                ui.set_max_width(grid_w);

                // Header bar
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Crafting Table")
                            .color(Color32::from_rgb(40, 40, 44))
                            .strong()
                            .size(15.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close [E]").clicked() {
                            actions.resume_game = true;
                        }
                    });
                });

                ui.label(
                    RichText::new("LMB Drag: Split Even  •  RMB Drag: Place 1  •  Shift: Craft All")
                        .color(Color32::from_rgb(80, 80, 86))
                        .size(10.5),
                );
                ui.add_space(10.0);

                // Centered 3x3 crafting grid -> output slot
                ui.horizontal(|ui| {
                    ui.add_space(56.0);
                    draw_crafting_matrix(
                        ui,
                        state,
                        3,
                        3,
                        slot_px,
                        gap,
                        shift_down,
                        hotbar_swap_key,
                        &mut drag_ctx,
                        &mut hovered_tooltip,
                    );
                });

                ui.add_space(14.0);

                ui.label(
                    RichText::new("Inventory")
                        .color(Color32::from_rgb(55, 55, 60))
                        .size(12.0),
                );
                ui.add_space(4.0);

                draw_player_storage_and_hotbar(
                    ui,
                    state,
                    slot_px,
                    gap,
                    shift_down,
                    hotbar_swap_key,
                    &mut drag_ctx,
                    &mut hovered_tooltip,
                );
            });
        });

    finish_container_overlay(ctx, state, area_resp.response.rect, hovered_tooltip, &drag_ctx);
    actions
}

#[allow(clippy::too_many_arguments)]
fn draw_crafting_matrix(
    ui: &mut egui::Ui,
    state: &mut UiState,
    width: usize,
    height: usize,
    slot_px: f32,
    gap: f32,
    shift_down: bool,
    hotbar_swap_key: Option<u8>,
    drag_ctx: &mut DragFrameContext,
    hovered_tooltip: &mut Option<(ItemKind, Option<u8>)>,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            for r in 0..height {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(gap);
                    for c in 0..width {
                        let slot_idx = (r * width + c) as u8;
                        handle_crafting_input_slot(
                            ui,
                            state,
                            slot_idx,
                            slot_px,
                            shift_down,
                            hotbar_swap_key,
                            drag_ctx,
                            hovered_tooltip,
                        );
                    }
                });
                if r + 1 < height {
                    ui.add_space(gap);
                }
            }
        });

        ui.add_space(12.0);

        let arrow_color = if state.crafting.output.is_some() {
            Color32::from_rgb(40, 128, 52)
        } else {
            Color32::from_rgb(75, 75, 80)
        };
        ui.label(RichText::new("→").color(arrow_color).size(24.0).strong());

        ui.add_space(12.0);

        handle_crafting_output_slot(
            ui,
            state,
            slot_px + 6.0,
            shift_down,
            hotbar_swap_key,
            drag_ctx.suppress_clicks,
            hovered_tooltip,
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_crafting_input_slot(
    ui: &mut egui::Ui,
    state: &mut UiState,
    slot_idx: u8,
    slot_px: f32,
    shift_down: bool,
    hotbar_swap_key: Option<u8>,
    drag_ctx: &mut DragFrameContext,
    hovered_tooltip: &mut Option<(ItemKind, Option<u8>)>,
) {
    let target = ContainerSlot::CraftingInput(slot_idx);
    let stack = state.crafting.slot(slot_idx as usize);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(slot_px), egui::Sense::click());

    update_drag_for_slot(state, drag_ctx, target, rect, stack);
    let display_stack = drag_ctx.preview_for(target).or(stack);
    let in_drag = state
        .drag_distribute
        .as_ref()
        .is_some_and(|d| d.slots.contains(&target));

    paint_slot_contents(
        ui.painter(),
        rect,
        None,
        display_stack,
        resp.hovered(),
        false,
        in_drag,
        &state.icons,
    );

    if resp.hovered() {
        if let Some(s) = display_stack {
            *hovered_tooltip = Some((s.kind, Some(s.count)));
        }
        if !drag_ctx.suppress_clicks {
            if let Some(hb_slot) = hotbar_swap_key {
                state.pending_commands.push(UiCommand::CraftingClickInput {
                    slot: slot_idx,
                    action: SlotClickAction::SwapHotbar(hb_slot),
                });
            }
        }
    }

    if drag_ctx.suppress_clicks {
        return;
    }

    if resp.clicked() {
        let action = if shift_down {
            SlotClickAction::ShiftLeft
        } else {
            SlotClickAction::Left
        };
        state.pending_commands.push(UiCommand::CraftingClickInput {
            slot: slot_idx,
            action,
        });
    } else if resp.secondary_clicked() {
        state.pending_commands.push(UiCommand::CraftingClickInput {
            slot: slot_idx,
            action: SlotClickAction::Right,
        });
    } else if resp.middle_clicked() {
        state.pending_commands.push(UiCommand::CraftingClickInput {
            slot: slot_idx,
            action: SlotClickAction::Middle,
        });
    }
}

fn handle_crafting_output_slot(
    ui: &mut egui::Ui,
    state: &mut UiState,
    slot_px: f32,
    shift_down: bool,
    hotbar_swap_key: Option<u8>,
    suppress_clicks: bool,
    hovered_tooltip: &mut Option<(ItemKind, Option<u8>)>,
) {
    let output = state.crafting.output;
    let resp = draw_slot_frame(ui, slot_px, None, output, output.is_some(), &state.icons);

    if resp.hovered() {
        if let Some(s) = output {
            *hovered_tooltip = Some((s.kind, Some(s.count)));
        }
        if !suppress_clicks {
            if let Some(hb_slot) = hotbar_swap_key {
                state.pending_commands.push(UiCommand::CraftingClickOutput {
                    action: SlotClickAction::SwapHotbar(hb_slot),
                });
            }
        }
    }

    if suppress_clicks {
        return;
    }

    if resp.clicked() {
        let action = if shift_down {
            SlotClickAction::ShiftLeft
        } else {
            SlotClickAction::Left
        };
        state
            .pending_commands
            .push(UiCommand::CraftingClickOutput { action });
    } else if resp.secondary_clicked() {
        state.pending_commands.push(UiCommand::CraftingClickOutput {
            action: SlotClickAction::Right,
        });
    } else if resp.middle_clicked() {
        state.pending_commands.push(UiCommand::CraftingClickOutput {
            action: SlotClickAction::Middle,
        });
    }
}

pub(super) fn finish_container_overlay(
    ctx: &egui::Context,
    state: &mut UiState,
    panel_rect: Rect,
    hovered_tooltip: Option<(ItemKind, Option<u8>)>,
    drag_ctx: &DragFrameContext,
) {
    // Flush same-frame press+release taps immediately so fast single clicks never stall.
    if let Some(drag_mode) = state.drag_distribute.as_ref().map(|d| d.mode) {
        let still_down = match drag_mode {
            DragDistributeMode::EvenSplit => drag_ctx.primary_down,
            DragDistributeMode::SingleEach => drag_ctx.secondary_down,
        };
        if !still_down {
            if let Some(finished) = state.drag_distribute.take() {
                if !finished.slots.is_empty() {
                    state.pending_commands.push(UiCommand::DragDistribute {
                        mode: finished.mode,
                        slots: finished.slots,
                    });
                }
            }
        }
    }

    // Click outside the container panel while holding a cursor stack drops it into the world.
    if !drag_ctx.suppress_clicks
        && state.drag_distribute.is_none()
        && state.inventory.cursor().is_some()
    {
        let (primary_clicked, secondary_clicked, click_pos) = ctx.input(|i| {
            (
                i.pointer.primary_clicked(),
                i.pointer.secondary_clicked(),
                i.pointer.interact_pos(),
            )
        });
        if let Some(pos) = click_pos {
            if !panel_rect.contains(pos) {
                if primary_clicked {
                    state
                        .pending_commands
                        .push(UiCommand::InventoryDropCursor { whole_stack: true });
                } else if secondary_clicked {
                    state
                        .pending_commands
                        .push(UiCommand::InventoryDropCursor { whole_stack: false });
                }
            }
        }
    }

    // Floating cursor stack painted above all panels at the mouse pointer.
    if let Some(cursor_stack) = state.inventory.cursor() {
        let display_count = drag_ctx.preview_cursor_count.unwrap_or(cursor_stack.count);
        if display_count > 0 {
            if let Some(pointer_pos) = ctx.input(|i| i.pointer.hover_pos()) {
                let painter = ctx.layer_painter(LayerId::new(
                    Order::Tooltip,
                    Id::new("voxel_cursor_stack"),
                ));
                let rect = Rect::from_center_size(pointer_pos, Vec2::splat(38.0));
                draw_slot_stack(
                    &painter,
                    rect,
                    SlotStack {
                        kind: cursor_stack.kind,
                        count: display_count,
                    },
                    &state.icons,
                    255,
                );
            }
        }
    } else if let Some((kind, count)) = hovered_tooltip {
        if let Some(pointer_pos) = ctx.input(|i| i.pointer.hover_pos()) {
            let painter =
                ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("voxel_slot_tooltip")));
            let name = state.icons.display_name(kind);
            let text = match count {
                Some(c) => format!("{name}  (x{c})"),
                None => name.to_owned(),
            };
            let font = FontId::monospace(12.0);
            let galley = painter.layout_no_wrap(text, font, Color32::WHITE);
            let box_size = galley.size() + Vec2::new(12.0, 8.0);
            let tip_rect = Rect::from_min_size(pointer_pos + Vec2::new(14.0, -24.0), box_size);
            painter.rect(
                tip_rect,
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(16, 12, 26, 232),
                Stroke::new(1.5_f32, Color32::from_rgb(94, 58, 168)),
                StrokeKind::Inside,
            );
            painter.galley(
                Pos2::new(tip_rect.left() + 6.0, tip_rect.top() + 4.0),
                galley,
                Color32::WHITE,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_creative_catalog_pane(
    ui: &mut egui::Ui,
    state: &mut UiState,
    cols: usize,
    catalog_w: f32,
    slot_px: f32,
    gap: f32,
    shift_down: bool,
    hovered_tooltip: &mut Option<(ItemKind, Option<u8>)>,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(catalog_w, 0.0),
        egui::Layout::top_down(egui::Align::LEFT),
        |ui| {
            ui.set_width(catalog_w);
            ui.set_max_width(catalog_w);

            // Category tabs + search filter
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (CreativeTab::All, "All"),
                    (CreativeTab::Blocks, "Blocks"),
                    (CreativeTab::Items, "Items"),
                ] {
                    if ui
                        .selectable_label(state.creative_tab == tab, label)
                        .clicked()
                    {
                        state.creative_tab = tab;
                    }
                }
            });

            ui.add_space(4.0);

            ui.add(
                egui::TextEdit::singleline(&mut state.creative_search)
                    .id(Id::new("voxel_creative_search"))
                    .hint_text("Search blocks & items...")
                    .desired_width(catalog_w - 8.0),
            );

            ui.add_space(6.0);

            let query = state.creative_search.trim().to_lowercase();
            let filtered: Vec<ItemKind> = state
                .icons
                .catalog
                .iter()
                .filter(|entry| {
                    let tab_ok = match state.creative_tab {
                        CreativeTab::All => true,
                        CreativeTab::Blocks => matches!(entry.kind, ItemKind::Block(_)),
                        CreativeTab::Items => matches!(entry.kind, ItemKind::Item(_)),
                    };
                    if !tab_ok {
                        return false;
                    }
                    if query.is_empty() {
                        return true;
                    }
                    entry.display_name.to_lowercase().contains(&query)
                        || entry.raw_name.to_lowercase().contains(&query)
                })
                .map(|e| e.kind)
                .collect();

            // WHY: `auto_shrink([true, false])` + `max_width(catalog_w)` prevents ScrollArea
            // from claiming all available horizontal Area space while keeping vertical height stable.
            egui::ScrollArea::vertical()
                .id_salt("voxel_creative_catalog_scroll")
                .max_width(catalog_w)
                .max_height(265.0)
                .auto_shrink([true, false])
                .show(ui, |ui| {
                    ui.set_min_width(catalog_w - 16.0);
                    if filtered.is_empty() {
                        ui.label(
                            RichText::new("No matching items")
                                .color(Color32::from_rgb(85, 85, 92))
                                .size(12.0),
                        );
                    } else {
                        for row in filtered.chunks(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::splat(gap);
                                for &kind in row {
                                    let resp = draw_slot_frame(
                                        ui,
                                        slot_px,
                                        None,
                                        Some(SlotStack { kind, count: 1 }),
                                        false,
                                        &state.icons,
                                    );
                                    if resp.hovered() {
                                        *hovered_tooltip = Some((kind, None));
                                    }
                                    if resp.clicked() {
                                        if shift_down {
                                            state.pending_commands.push(
                                                UiCommand::CreativeCatalog(
                                                    CreativeCatalogAction::QuickMoveToInventory {
                                                        kind,
                                                    },
                                                ),
                                            );
                                        } else {
                                            state.pending_commands.push(
                                                UiCommand::CreativeCatalog(
                                                    CreativeCatalogAction::TakeToCursor {
                                                        kind,
                                                        full_stack: true,
                                                    },
                                                ),
                                            );
                                        }
                                    } else if resp.secondary_clicked() {
                                        state.pending_commands.push(UiCommand::CreativeCatalog(
                                            CreativeCatalogAction::TakeToCursor {
                                                kind,
                                                full_stack: false,
                                            },
                                        ));
                                    }
                                }
                            });
                            ui.add_space(gap);
                        }
                    }
                });
        },
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_player_storage_and_hotbar(
    ui: &mut egui::Ui,
    state: &mut UiState,
    slot_px: f32,
    gap: f32,
    shift_down: bool,
    hotbar_swap_key: Option<u8>,
    drag_ctx: &mut DragFrameContext,
    hovered_tooltip: &mut Option<(ItemKind, Option<u8>)>,
) {
    // Main 3x9 storage grid (slots 9..36)
    for row in 0..3usize {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(gap);
            for col in 0..9usize {
                let slot_idx = (9 + row * 9 + col) as u8;
                handle_interactive_slot(
                    ui,
                    state,
                    slot_idx,
                    slot_px,
                    None,
                    false,
                    shift_down,
                    hotbar_swap_key,
                    drag_ctx,
                    hovered_tooltip,
                );
            }
        });
        ui.add_space(gap);
    }

    ui.add_space(8.0);

    // Bottom 1x9 hotbar mirror (slots 0..9)
    let active_hb = state.inventory.selected_hotbar();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        for col in 0..9u8 {
            let tag = format!("{}", col + 1);
            handle_interactive_slot(
                ui,
                state,
                col,
                slot_px,
                Some(&tag),
                col == active_hb,
                shift_down,
                hotbar_swap_key,
                drag_ctx,
                hovered_tooltip,
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_interactive_slot(
    ui: &mut egui::Ui,
    state: &mut UiState,
    slot_idx: u8,
    slot_px: f32,
    tag: Option<&str>,
    active: bool,
    shift_down: bool,
    hotbar_swap_key: Option<u8>,
    drag_ctx: &mut DragFrameContext,
    hovered_tooltip: &mut Option<(ItemKind, Option<u8>)>,
) {
    let target = ContainerSlot::Inventory(slot_idx);
    let stack = state.inventory.slot(slot_idx as usize);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(slot_px), egui::Sense::click());

    update_drag_for_slot(state, drag_ctx, target, rect, stack);
    let display_stack = drag_ctx.preview_for(target).or(stack);
    let in_drag = state
        .drag_distribute
        .as_ref()
        .is_some_and(|d| d.slots.contains(&target));

    paint_slot_contents(
        ui.painter(),
        rect,
        tag,
        display_stack,
        resp.hovered(),
        active,
        in_drag,
        &state.icons,
    );

    if resp.hovered() {
        if let Some(s) = display_stack {
            *hovered_tooltip = Some((s.kind, Some(s.count)));
        }
        if !drag_ctx.suppress_clicks {
            if let Some(hb_slot) = hotbar_swap_key {
                state.pending_commands.push(UiCommand::InventoryClick {
                    slot: slot_idx,
                    action: SlotClickAction::SwapHotbar(hb_slot),
                });
            }
        }
    }

    if drag_ctx.suppress_clicks {
        return;
    }

    if resp.clicked() {
        let action = if shift_down {
            SlotClickAction::ShiftLeft
        } else {
            SlotClickAction::Left
        };
        state.pending_commands.push(UiCommand::InventoryClick {
            slot: slot_idx,
            action,
        });
    } else if resp.secondary_clicked() {
        state.pending_commands.push(UiCommand::InventoryClick {
            slot: slot_idx,
            action: SlotClickAction::Right,
        });
    } else if resp.middle_clicked() {
        state.pending_commands.push(UiCommand::InventoryClick {
            slot: slot_idx,
            action: SlotClickAction::Middle,
        });
    }
}

fn draw_placeholder_slot(ui: &mut egui::Ui, size: f32, tag: Option<&str>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_slot_bevel(ui.painter(), rect, false, false);
    if let Some(t) = tag {
        ui.painter().text(
            Pos2::new(rect.left() + 4.0, rect.top() + 3.0),
            Align2::LEFT_TOP,
            t,
            FontId::monospace(10.0),
            Color32::from_rgb(80, 80, 84),
        );
    }
}

fn draw_slot_frame(
    ui: &mut egui::Ui,
    size: f32,
    tag: Option<&str>,
    stack: Option<SlotStack>,
    active: bool,
    icons: &super::icons::UiIcons,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    paint_slot_contents(
        ui.painter(),
        rect,
        tag,
        stack,
        response.hovered(),
        active,
        false,
        icons,
    );
    response
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_slot_contents(
    p: &egui::Painter,
    rect: Rect,
    tag: Option<&str>,
    stack: Option<SlotStack>,
    hovered: bool,
    active: bool,
    in_drag: bool,
    icons: &super::icons::UiIcons,
) {
    paint_slot_bevel(p, rect, hovered, active);

    if in_drag {
        p.rect_filled(
            rect.shrink(1.5),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(255, 255, 255, 55),
        );
    }

    if let Some(s) = stack {
        draw_slot_stack(p, rect, s, icons, 250);
    }

    if let Some(t) = tag {
        p.text(
            Pos2::new(rect.left() + 3.0, rect.top() + 2.0),
            Align2::LEFT_TOP,
            t,
            FontId::monospace(9.5),
            Color32::from_rgb(72, 72, 76),
        );
    }
}

fn paint_slot_bevel(p: &egui::Painter, rect: Rect, hovered: bool, active: bool) {
    let fill = if hovered {
        Color32::from_rgb(166, 166, 174)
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

    if active {
        p.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(2.0_f32, Color32::from_rgb(255, 255, 255)),
            StrokeKind::Inside,
        );
    }
}

pub(super) fn pressed_hotbar_key(ctx: &egui::Context) -> Option<u8> {
    const KEYS: [Key; 9] = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ];
    ctx.input(|i| {
        KEYS.iter()
            .position(|&k| i.key_pressed(k))
            .map(|idx| idx as u8)
    })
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

pub(super) fn draw_modal_backdrop(ctx: &egui::Context, id: &str, alpha: u8) {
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
