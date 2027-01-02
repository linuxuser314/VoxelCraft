use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Margin, Order, Pos2, Rect, RichText, Stroke,
    StrokeKind, Vec2,
};
use world::{
    ANVIL_SLOT_LEFT, ANVIL_SLOT_OUTPUT, ANVIL_SLOT_RIGHT, BREWING_SLOT_FUEL,
    BREWING_SLOT_INGREDIENT, ContainerKind, ContainerMeta, ContainerSlot, ContainerSnapshot,
    ENCHANT_SLOT_LAPIS, ENCHANT_SLOT_TARGET, FURNACE_SLOT_FUEL, FURNACE_SLOT_INPUT,
    FURNACE_SLOT_OUTPUT, ItemKind, SlotClickAction, SlotRole,
};

use super::overlays::{
    DragFrameContext, OverlayActions, begin_drag_frame, draw_modal_backdrop,
    draw_player_storage_and_hotbar, finish_container_overlay, paint_slot_contents,
    pressed_hotbar_key, update_drag_for_slot,
};
use super::{UiCommand, UiState};

const SLOT_PX: f32 = 36.0;
const SLOT_GAP: f32 = 3.0;

// 13x13 pixel-art furnace flame ('#' outer orange, 'O' mid flame, 'Y' bright core)
const FLAME_SPRITE: [&str; 13] = [
    "......#......",
    ".....#O#.....",
    "....#OOO#....",
    "...#O#Y#O#...",
    "..#OOYYYOO#..",
    ".#OOYYYYYOO#.",
    ".#OYYYYYYYO#.",
    "#OOYYYYYYYOO#",
    "#OYYYYYYYYYO#",
    "#OYYYYYYYYYO#",
    ".#OOYYYYYOO#.",
    "..#OOOOOOO#..",
    "...#######...",
];

// 18x11 pixel-art right-pointing progress arrow
const ARROW_SPRITE: [&str; 11] = [
    "..........#.......",
    "..........##......",
    "..........###.....",
    "##############....",
    "###############...",
    "################..",
    "###############...",
    "##############....",
    "..........###.....",
    "..........##......",
    "..........#.......",
];

/// Visual styling and copy tailored to each `ContainerKind`.
struct ContainerTheme {
    title: &'static str,
    subtitle: &'static str,
    panel_fill: Color32,
    border_color: Color32,
    header_fill: Color32,
    title_color: Color32,
    subtitle_color: Color32,
}

fn theme_for(kind: ContainerKind, lit: bool) -> ContainerTheme {
    match kind {
        ContainerKind::Chest => ContainerTheme {
            title: "Chest",
            subtitle: "27-Slot Storage  •  Shift+Click: Quick Move  •  Drag: Split / Place 1",
            panel_fill: Color32::from_rgb(202, 194, 182),
            border_color: Color32::from_rgb(78, 56, 36),
            header_fill: Color32::from_rgb(138, 98, 58),
            title_color: Color32::from_rgb(252, 245, 232),
            subtitle_color: Color32::from_rgb(78, 66, 52),
        },
        ContainerKind::Furnace => ContainerTheme {
            title: if lit { "Furnace  (Lit)" } else { "Furnace" },
            subtitle: "Smelt Ores, Stone, Sand, Clay, Logs & Food  •  Take Output to Claim XP",
            panel_fill: Color32::from_rgb(196, 196, 198),
            border_color: if lit {
                Color32::from_rgb(186, 88, 32)
            } else {
                Color32::from_rgb(62, 62, 68)
            },
            header_fill: if lit {
                Color32::from_rgb(142, 64, 28)
            } else {
                Color32::from_rgb(82, 84, 90)
            },
            title_color: Color32::from_rgb(250, 244, 238),
            subtitle_color: Color32::from_rgb(74, 74, 80),
        },
        ContainerKind::EnchantingTable => ContainerTheme {
            title: "Enchanting Table",
            subtitle: "Enchanting mechanics coming soon  •  Slots return items when closed",
            panel_fill: Color32::from_rgb(196, 190, 206),
            border_color: Color32::from_rgb(68, 40, 102),
            header_fill: Color32::from_rgb(82, 46, 126),
            title_color: Color32::from_rgb(245, 236, 255),
            subtitle_color: Color32::from_rgb(74, 62, 92),
        },
        ContainerKind::Anvil => ContainerTheme {
            title: "Repair & Name",
            subtitle: "Repair & combine mechanics coming soon  •  Slots return items when closed",
            panel_fill: Color32::from_rgb(194, 196, 200),
            border_color: Color32::from_rgb(54, 58, 66),
            header_fill: Color32::from_rgb(70, 74, 84),
            title_color: Color32::from_rgb(240, 242, 248),
            subtitle_color: Color32::from_rgb(72, 76, 84),
        },
        ContainerKind::BrewingStand => ContainerTheme {
            title: "Brewing Stand",
            subtitle: "Potion brewing mechanics coming soon  •  Persistent 5-slot storage",
            panel_fill: Color32::from_rgb(202, 198, 188),
            border_color: Color32::from_rgb(112, 84, 34),
            header_fill: Color32::from_rgb(138, 100, 38),
            title_color: Color32::from_rgb(255, 248, 228),
            subtitle_color: Color32::from_rgb(84, 74, 54),
        },
    }
}

/// Shared per-frame slot & input context passed to each `ContainerKind` body renderer.
struct ContainerDrawCtx<'a> {
    state: &'a mut UiState,
    snapshot: &'a ContainerSnapshot,
    shift_down: bool,
    hotbar_swap_key: Option<u8>,
    drag_ctx: &'a mut DragFrameContext,
    hovered_tooltip: &'a mut Option<(ItemKind, Option<u8>)>,
}

impl ContainerDrawCtx<'_> {
    /// Draws a single interactive container slot with optional empty-slot hint label & role rules.
    fn draw_slot(
        &mut self,
        ui: &mut egui::Ui,
        slot_idx: usize,
        size: f32,
        empty_hint: Option<&str>,
        highlight_border: bool,
    ) {
        let idx_u8 = slot_idx as u8;
        let role = self.snapshot.kind.slot_role(slot_idx);
        let stack = self.snapshot.slot(slot_idx);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());

        let target = ContainerSlot::Container(idx_u8);
        if role != SlotRole::OutputOnly {
            update_drag_for_slot(self.state, self.drag_ctx, target, rect, stack);
        }

        let display_stack = if role != SlotRole::OutputOnly {
            self.drag_ctx.preview_for(target).or(stack)
        } else {
            stack
        };
        let in_drag = role != SlotRole::OutputOnly
            && self
                .state
                .drag_distribute
                .as_ref()
                .is_some_and(|d| d.slots.contains(&target));

        paint_slot_contents(
            ui.painter(),
            rect,
            None,
            display_stack,
            resp.hovered(),
            highlight_border,
            in_drag,
            &self.state.icons,
        );

        if display_stack.is_none() {
            if let Some(hint) = empty_hint {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    hint,
                    FontId::monospace(8.5),
                    Color32::from_rgb(92, 92, 98),
                );
            }
        }

        if resp.hovered() {
            if let Some(s) = display_stack {
                *self.hovered_tooltip = Some((s.kind, Some(s.count)));
            }
            if !self.drag_ctx.suppress_clicks {
                if let Some(hb_slot) = self.hotbar_swap_key {
                    self.state.pending_commands.push(UiCommand::ContainerClick {
                        slot: idx_u8,
                        action: SlotClickAction::SwapHotbar(hb_slot),
                    });
                }
            }
        }

        if self.drag_ctx.suppress_clicks {
            return;
        }

        if resp.clicked() {
            let action = if self.shift_down {
                SlotClickAction::ShiftLeft
            } else {
                SlotClickAction::Left
            };
            self.state.pending_commands.push(UiCommand::ContainerClick {
                slot: idx_u8,
                action,
            });
        } else if resp.secondary_clicked() {
            self.state.pending_commands.push(UiCommand::ContainerClick {
                slot: idx_u8,
                action: SlotClickAction::Right,
            });
        } else if resp.middle_clicked() {
            self.state.pending_commands.push(UiCommand::ContainerClick {
                slot: idx_u8,
                action: SlotClickAction::Middle,
            });
        }
    }
}

/// Renders the active unified container window with per-`ContainerKind` visuals, title,
/// dedicated top layout, and shared bottom 36-slot player inventory.
pub fn draw_container_overlay(ctx: &egui::Context, state: &mut UiState) -> OverlayActions {
    let mut actions = OverlayActions::default();
    let Some(snapshot) = state.container.clone() else {
        return actions;
    };

    draw_modal_backdrop(ctx, "voxel_container_backdrop", 135);

    let shift_down = ctx.input(|i| i.modifiers.shift);
    let hotbar_swap_key = if ctx.wants_keyboard_input() {
        None
    } else {
        pressed_hotbar_key(ctx)
    };
    let mut drag_ctx = begin_drag_frame(ctx, state, shift_down);
    let mut hovered_tooltip: Option<(ItemKind, Option<u8>)> = None;

    let lit = matches!(
        snapshot.meta,
        ContainerMeta::Furnace {
            burn_remaining,
            ..
        } if burn_remaining > 0
    );
    let theme = theme_for(snapshot.kind, lit);

    let area_resp = egui::Area::new(Id::new("voxel_container_panel"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let panel_frame = egui::Frame::default()
                .fill(theme.panel_fill)
                .stroke(Stroke::new(2.5_f32, theme.border_color))
                .inner_margin(Margin::same(14))
                .corner_radius(CornerRadius::same(2));

            panel_frame.show(ui, |ui| {
                let grid_w = 9.0 * SLOT_PX + 8.0 * SLOT_GAP;
                // KEEP: When Villager trading or side drawers are added, widen `panel_w` here
                // and render a left-docked list beside this main column.
                ui.set_width(grid_w);
                ui.set_max_width(grid_w);

                // Distinct per-container banner header
                let header_frame = egui::Frame::default()
                    .fill(theme.header_fill)
                    .inner_margin(Margin::symmetric(8, 5))
                    .corner_radius(CornerRadius::same(2));
                header_frame.show(ui, |ui| {
                    ui.set_width(grid_w - 16.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(theme.title)
                                .color(theme.title_color)
                                .strong()
                                .size(15.0),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close [E]").clicked() {
                                actions.resume_game = true;
                            }
                        });
                    });
                });

                ui.add_space(4.0);
                ui.label(
                    RichText::new(theme.subtitle)
                        .color(theme.subtitle_color)
                        .size(10.5),
                );
                ui.add_space(10.0);

                // Dedicated body layout per ContainerKind
                {
                    let mut draw_ctx = ContainerDrawCtx {
                        state,
                        snapshot: &snapshot,
                        shift_down,
                        hotbar_swap_key,
                        drag_ctx: &mut drag_ctx,
                        hovered_tooltip: &mut hovered_tooltip,
                    };

                    match snapshot.kind {
                        ContainerKind::Chest => draw_chest_body(ui, &mut draw_ctx),
                        ContainerKind::Furnace => draw_furnace_body(ui, &mut draw_ctx),
                        ContainerKind::EnchantingTable => {
                            draw_enchanting_table_body(ui, &mut draw_ctx)
                        }
                        ContainerKind::Anvil => draw_anvil_body(ui, &mut draw_ctx),
                        ContainerKind::BrewingStand => draw_brewing_stand_body(ui, &mut draw_ctx),
                    }
                }

                ui.add_space(12.0);
                let (sep_rect, _) =
                    ui.allocate_exact_size(Vec2::new(grid_w, 2.0), egui::Sense::hover());
                ui.painter().rect_filled(
                    sep_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(60, 60, 66, 90),
                );
                ui.add_space(6.0);

                ui.label(
                    RichText::new("Inventory")
                        .color(Color32::from_rgb(55, 55, 60))
                        .strong()
                        .size(12.0),
                );
                ui.add_space(4.0);

                draw_player_storage_and_hotbar(
                    ui,
                    state,
                    SLOT_PX,
                    SLOT_GAP,
                    shift_down,
                    hotbar_swap_key,
                    &mut drag_ctx,
                    &mut hovered_tooltip,
                );
            });
        });

    finish_container_overlay(
        ctx,
        state,
        area_resp.response.rect,
        hovered_tooltip,
        &drag_ctx,
    );
    actions
}

fn draw_chest_body(ui: &mut egui::Ui, ctx: &mut ContainerDrawCtx<'_>) {
    for row in 0..3usize {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(SLOT_GAP);
            for col in 0..9usize {
                let idx = row * 9 + col;
                ctx.draw_slot(ui, idx, SLOT_PX, None, false);
            }
        });
        if row + 1 < 3 {
            ui.add_space(SLOT_GAP);
        }
    }
}

fn draw_furnace_body(ui: &mut egui::Ui, ctx: &mut ContainerDrawCtx<'_>) {
    let (burn_rem, burn_total, smelt_prog, smelt_total, stored_xp) = match ctx.snapshot.meta {
        ContainerMeta::Furnace {
            burn_remaining,
            burn_total,
            smelt_progress,
            smelt_total,
            stored_xp,
        } => (
            burn_remaining,
            burn_total,
            smelt_progress,
            smelt_total,
            stored_xp,
        ),
        _ => (0, 0, 0, 200, 0),
    };

    let burn_frac = if burn_total > 0 {
        (burn_rem as f32 / burn_total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let smelt_frac = if smelt_total > 0 {
        (smelt_prog as f32 / smelt_total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let output_ready = ctx.snapshot.slot(FURNACE_SLOT_OUTPUT).is_some();

    ui.horizontal(|ui| {
        ui.add_space(68.0);

        // Left column: Input -> Flame gauge -> Fuel
        ui.vertical(|ui| {
            ctx.draw_slot(ui, FURNACE_SLOT_INPUT, SLOT_PX, Some("IN"), false);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(5.0);
                draw_flame_gauge(ui, burn_frac);
            });
            ui.add_space(6.0);
            ctx.draw_slot(ui, FURNACE_SLOT_FUEL, SLOT_PX, Some("FUEL"), false);
        });

        ui.add_space(22.0);

        // Center: Smelt progress arrow + live status label
        ui.vertical(|ui| {
            ui.add_space(34.0);
            draw_smelt_arrow(ui, smelt_frac);
            ui.add_space(6.0);
            let status = if smelt_prog > 0 {
                format!("{}%", (smelt_frac * 100.0).round() as u32)
            } else if burn_rem > 0 {
                format!("{:.1}s", burn_rem as f32 * 0.05)
            } else {
                "Idle".to_owned()
            };
            ui.label(
                RichText::new(status)
                    .monospace()
                    .size(11.0)
                    .color(if burn_rem > 0 {
                        Color32::from_rgb(165, 68, 22)
                    } else {
                        Color32::from_rgb(86, 86, 92)
                    }),
            );
        });

        ui.add_space(22.0);

        // Right: Oversized Output slot + stored XP badge
        ui.vertical(|ui| {
            ui.add_space(26.0);
            ctx.draw_slot(
                ui,
                FURNACE_SLOT_OUTPUT,
                SLOT_PX + 8.0,
                Some("OUT"),
                output_ready,
            );
            ui.add_space(8.0);
            if stored_xp > 0 {
                let badge_frame = egui::Frame::default()
                    .fill(Color32::from_rgb(30, 56, 26))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(112, 220, 68)))
                    .inner_margin(Margin::symmetric(6, 2))
                    .corner_radius(CornerRadius::same(2));
                badge_frame.show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("+{stored_xp} XP"))
                            .monospace()
                            .strong()
                            .size(11.0)
                            .color(Color32::from_rgb(148, 252, 92)),
                    );
                });
            }
        });
    });
}

fn draw_enchanting_table_body(ui: &mut egui::Ui, ctx: &mut ContainerDrawCtx<'_>) {
    ui.horizontal(|ui| {
        ui.add_space(12.0);

        // Left: Target item + Lapis slots
        ui.vertical(|ui| {
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                ctx.draw_slot(ui, ENCHANT_SLOT_TARGET, SLOT_PX, Some("ITEM"), false);
                ctx.draw_slot(ui, ENCHANT_SLOT_LAPIS, SLOT_PX, Some("LAPIS"), false);
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new("Item + Lapis")
                    .color(Color32::from_rgb(76, 62, 94))
                    .size(10.5),
            );
        });

        ui.add_space(20.0);

        // Right: Three styled enchanting tier preview bars
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (tier, cost) in [("I", "Lv 1"), ("II", "Lv 2"), ("III", "Lv 3")] {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(204.0, 26.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(
                    rect,
                    CornerRadius::same(2),
                    Color32::from_rgb(122, 112, 138),
                );
                p.rect_stroke(
                    rect,
                    CornerRadius::same(2),
                    Stroke::new(1.5_f32, Color32::from_rgb(68, 52, 92)),
                    StrokeKind::Inside,
                );
                p.text(
                    Pos2::new(rect.left() + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("Tier {tier}  •  Coming Soon"),
                    FontId::monospace(11.0),
                    Color32::from_rgb(232, 224, 245),
                );
                p.text(
                    Pos2::new(rect.right() - 8.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    cost,
                    FontId::monospace(11.0),
                    Color32::from_rgb(154, 232, 116),
                );
            }
        });
    });
}

fn draw_anvil_body(ui: &mut egui::Ui, ctx: &mut ContainerDrawCtx<'_>) {
    // Non-interactive rename field preview bar
    let (name_rect, _) = ui.allocate_exact_size(Vec2::new(348.0, 24.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        name_rect,
        CornerRadius::same(2),
        Color32::from_rgb(62, 64, 70),
    );
    p.rect_stroke(
        name_rect,
        CornerRadius::same(2),
        Stroke::new(1.5_f32, Color32::from_rgb(38, 40, 46)),
        StrokeKind::Inside,
    );
    p.text(
        Pos2::new(name_rect.left() + 8.0, name_rect.center().y),
        Align2::LEFT_CENTER,
        "Item rename field (WIP)",
        FontId::monospace(11.5),
        Color32::from_rgb(172, 176, 186),
    );

    ui.add_space(12.0);

    ui.horizontal(|ui| {
        ui.add_space(46.0);
        ctx.draw_slot(ui, ANVIL_SLOT_LEFT, SLOT_PX, Some("ITEM"), false);
        ui.add_space(12.0);
        ui.label(
            RichText::new("+")
                .size(22.0)
                .strong()
                .color(Color32::from_rgb(70, 72, 78)),
        );
        ui.add_space(12.0);
        ctx.draw_slot(ui, ANVIL_SLOT_RIGHT, SLOT_PX, Some("MAT"), false);
        ui.add_space(16.0);
        ui.label(
            RichText::new("→")
                .size(22.0)
                .strong()
                .color(Color32::from_rgb(70, 72, 78)),
        );
        ui.add_space(16.0);
        ctx.draw_slot(ui, ANVIL_SLOT_OUTPUT, SLOT_PX + 4.0, Some("OUT"), false);
    });
}

fn draw_brewing_stand_body(ui: &mut egui::Ui, ctx: &mut ContainerDrawCtx<'_>) {
    ui.horizontal(|ui| {
        ui.add_space(28.0);

        // Left: Blaze fuel slot + vertical blaze bar
        ui.vertical(|ui| {
            ctx.draw_slot(ui, BREWING_SLOT_FUEL, SLOT_PX, Some("BLAZE"), false);
            ui.add_space(6.0);
            let (bar_rect, _) =
                ui.allocate_exact_size(Vec2::new(SLOT_PX, 8.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(bar_rect, CornerRadius::ZERO, Color32::from_rgb(66, 58, 46));
            p.rect_stroke(
                bar_rect,
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, Color32::from_rgb(38, 32, 24)),
                StrokeKind::Inside,
            );
        });

        ui.add_space(36.0);

        // Center: Top ingredient slot branching into 3 bottle slots
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.add_space(SLOT_PX + 10.0);
                ctx.draw_slot(ui, BREWING_SLOT_INGREDIENT, SLOT_PX, Some("ING"), false);
            });
            ui.add_space(6.0);

            let (pipe_rect, _) =
                ui.allocate_exact_size(Vec2::new(SLOT_PX * 3.0 + 20.0, 14.0), egui::Sense::hover());
            let p = ui.painter();
            let pipe_stroke = Stroke::new(2.0_f32, Color32::from_rgb(106, 94, 72));
            let cx = pipe_rect.center().x;
            let mid_y = pipe_rect.center().y;
            let left_x = pipe_rect.left() + SLOT_PX * 0.5;
            let right_x = pipe_rect.right() - SLOT_PX * 0.5;
            p.line_segment(
                [
                    Pos2::new(cx, pipe_rect.top()),
                    Pos2::new(cx, pipe_rect.bottom()),
                ],
                pipe_stroke,
            );
            p.line_segment(
                [Pos2::new(left_x, mid_y), Pos2::new(right_x, mid_y)],
                pipe_stroke,
            );
            p.line_segment(
                [
                    Pos2::new(left_x, mid_y),
                    Pos2::new(left_x, pipe_rect.bottom()),
                ],
                pipe_stroke,
            );
            p.line_segment(
                [
                    Pos2::new(right_x, mid_y),
                    Pos2::new(right_x, pipe_rect.bottom()),
                ],
                pipe_stroke,
            );

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ctx.draw_slot(ui, 2, SLOT_PX, Some("BTL"), false);
                ctx.draw_slot(ui, 3, SLOT_PX, Some("BTL"), false);
                ctx.draw_slot(ui, 4, SLOT_PX, Some("BTL"), false);
            });
        });
    });
}

fn draw_flame_gauge(ui: &mut egui::Ui, burn_fraction: f32) {
    let pixel = 2.0;
    let rows = FLAME_SPRITE.len();
    let cols = FLAME_SPRITE[0].len();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(cols as f32 * pixel, rows as f32 * pixel),
        egui::Sense::hover(),
    );
    let p = ui.painter();
    let lit_rows = (burn_fraction.clamp(0.0, 1.0) * rows as f32).ceil() as usize;
    let lit_start_row = rows.saturating_sub(lit_rows);

    for (ry, row) in FLAME_SPRITE.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            if ch == '.' {
                continue;
            }
            let color = if ry >= lit_start_row && burn_fraction > 0.0 {
                match ch {
                    '#' => Color32::from_rgb(218, 76, 20),
                    'O' => Color32::from_rgb(245, 148, 32),
                    'Y' => Color32::from_rgb(255, 224, 86),
                    _ => Color32::TRANSPARENT,
                }
            } else {
                Color32::from_rgb(104, 102, 106)
            };
            let cell = Rect::from_min_size(
                Pos2::new(
                    rect.left() + rx as f32 * pixel,
                    rect.top() + ry as f32 * pixel,
                ),
                Vec2::splat(pixel),
            );
            p.rect_filled(cell, CornerRadius::ZERO, color);
        }
    }
}

fn draw_smelt_arrow(ui: &mut egui::Ui, smelt_fraction: f32) {
    let pixel = 2.0;
    let rows = ARROW_SPRITE.len();
    let cols = ARROW_SPRITE[0].len();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(cols as f32 * pixel, rows as f32 * pixel),
        egui::Sense::hover(),
    );
    let p = ui.painter();
    let filled_cols = (smelt_fraction.clamp(0.0, 1.0) * cols as f32).round() as usize;

    for (ry, row) in ARROW_SPRITE.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            if ch != '#' {
                continue;
            }
            let color = if rx < filled_cols && smelt_fraction > 0.0 {
                Color32::from_rgb(246, 246, 250)
            } else {
                Color32::from_rgb(108, 108, 114)
            };
            let cell = Rect::from_min_size(
                Pos2::new(
                    rect.left() + rx as f32 * pixel,
                    rect.top() + ry as f32 * pixel,
                ),
                Vec2::splat(pixel),
            );
            p.rect_filled(cell, CornerRadius::ZERO, color);
        }
    }
}
