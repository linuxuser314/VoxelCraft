use egui::{Color32, CornerRadius, FontId, Id, LayerId, Order, Pos2, Rect, Vec2};
use world::CHUNK_SIZE;

use super::UiState;
use crate::telemetry::{DebugMetrics, cardinal_from_yaw, format_bytes};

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
        Some(([tx, ty, tz], id, name)) => {
            format!("Target: {} {} {}  ({} #{})", tx, ty, tz, name, id)
        }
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

#[inline]
fn on_off(flag: bool) -> &'static str {
    if flag { "ON" } else { "OFF" }
}
