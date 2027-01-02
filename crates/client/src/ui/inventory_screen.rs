use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Margin, Order, Pos2, RichText, Stroke, StrokeKind,
    Vec2,
};
use world::{ContainerSlot, CreativeCatalogAction, GameMode, ItemKind, SlotClickAction, SlotStack};

use super::overlays::{
    DragFrameContext, OverlayActions, begin_drag_frame, draw_modal_backdrop,
    draw_player_storage_and_hotbar, finish_container_overlay, paint_slot_bevel,
    paint_slot_contents, pressed_hotbar_key, update_drag_for_slot,
};
use super::{CreativeTab, UiCommand, UiState};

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
                let catalog_w =
                    catalog_cols as f32 * slot_px + (catalog_cols - 1) as f32 * gap + 18.0;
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

    finish_container_overlay(
        ctx,
        state,
        area_resp.response.rect,
        hovered_tooltip,
        &drag_ctx,
    );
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
                    RichText::new(
                        "LMB Drag: Split Even  •  RMB Drag: Place 1  •  Shift: Craft All",
                    )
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

    finish_container_overlay(
        ctx,
        state,
        area_resp.response.rect,
        hovered_tooltip,
        &drag_ctx,
    );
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
        if !drag_ctx.suppress_clicks
            && let Some(hb_slot) = hotbar_swap_key
        {
            state.pending_commands.push(UiCommand::CraftingClickInput {
                slot: slot_idx,
                action: SlotClickAction::SwapHotbar(hb_slot),
            });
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
        if !suppress_clicks && let Some(hb_slot) = hotbar_swap_key {
            state.pending_commands.push(UiCommand::CraftingClickOutput {
                action: SlotClickAction::SwapHotbar(hb_slot),
            });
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
                                        Some(SlotStack {
                                            kind,
                                            count: 1,
                                            flags: 0,
                                            extra: None,
                                        }),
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
