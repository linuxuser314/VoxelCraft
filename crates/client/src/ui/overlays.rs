use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Key, LayerId, Order, Pos2, Rect, Stroke, StrokeKind,
    Vec2,
};
use world::{
    ContainerSlot, DragDistributeMode, ItemKind, SlotClickAction, SlotStack,
    preview_container_drag_distribute, preview_drag_distribute,
};

use super::hud::draw_slot_stack;
use super::{ActiveScreen, DragDistributeState, UiCommand, UiState};

// KEEP: Re-export split screen entry points so ui/mod.rs and callers keep stable module paths.
pub use super::chat::draw_chat_overlay;
pub use super::debug_overlay::draw_debug_overlay;
pub use super::inventory_screen::{draw_crafting_table_overlay, draw_inventory_overlay};
pub use super::pause::draw_pause_overlay;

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

pub(super) fn paint_slot_bevel(p: &egui::Painter, rect: Rect, hovered: bool, active: bool) {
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

pub(super) fn draw_modal_backdrop(ctx: &egui::Context, id: &str, alpha: u8) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Middle, Id::new(id)));
    painter.rect_filled(
        screen,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(8, 10, 14, alpha),
    );
}
