use egui::{Align2, Color32, CornerRadius, Id, Margin, Order, RichText, Stroke, Vec2};

use super::UiState;
use super::overlays::{OverlayActions, draw_modal_backdrop};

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
