mod interaction;
mod player;
mod render;
mod telemetry;
mod ui;

use glam::Vec3;
use server::{ClientToServer, ServerHandle, ServerToClient, spawn_local_server};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};
use world::CHUNK_SIZE;

use interaction::{BlockInteractor, InteractionAction};
use player::PlayerController;
use render::Renderer;
use telemetry::{DebugMetrics, RenderStats, TelemetryTracker};
use ui::{InputTarget, UiCommand, UiOverlay};

const SEED: u32 = 42;
const RENDER_DISTANCE: i32 = 16;
const MAX_CHUNKS_INGESTED_PER_FRAME: usize = 128;
const MAX_MESHES_PER_FRAME: usize = 48;

struct App {
    server: ServerHandle,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    ui: UiOverlay,
    player: PlayerController,
    interactor: BlockInteractor,
    telemetry: TelemetryTracker,
    active_render_distance: i32,
    last_title: String,
    last_frame: Instant,
    last_player_chunk: Option<(i32, i32)>,
    last_sent_player_pose: Option<(Vec3, Vec3)>,
}

impl App {
    fn new() -> Self {
        let ui = UiOverlay::new(RENDER_DISTANCE);
        let player = PlayerController::new(
            Vec3::new(8.0, 165.0, 26.0),
            -std::f32::consts::FRAC_PI_2,
            -0.35,
            ui.game_mode(),
        );
        Self {
            server: spawn_local_server(SEED),
            window: None,
            renderer: None,
            ui,
            player,
            interactor: BlockInteractor::new(),
            telemetry: TelemetryTracker::new(),
            active_render_distance: RENDER_DISTANCE,
            last_title: String::new(),
            last_frame: Instant::now(),
            last_player_chunk: None,
            last_sent_player_pose: None,
        }
    }

    fn sync_ui_state(&mut self) {
        self.player.set_mode(self.ui.game_mode());
        self.player.set_hotbar_slot(self.ui.hotbar_slot());
        self.flush_ui_commands();
    }

    fn flush_ui_commands(&mut self) {
        for cmd in self.ui.take_commands() {
            let msg = match cmd {
                UiCommand::SetGameMode(game_mode) => ClientToServer::SetGameMode { game_mode },
                UiCommand::SelectHotbarSlot(slot) => ClientToServer::SelectHotbarSlot { slot },
                UiCommand::InventoryClick { slot, action } => {
                    ClientToServer::InventoryClick { slot, action }
                }
                UiCommand::CraftingClickInput { slot, action } => {
                    ClientToServer::CraftingClickInput { slot, action }
                }
                UiCommand::CraftingClickOutput { action } => {
                    ClientToServer::CraftingClickOutput { action }
                }
                UiCommand::ContainerClick { slot, action } => {
                    ClientToServer::ContainerClick { slot, action }
                }
                UiCommand::DragDistribute { mode, slots } => {
                    ClientToServer::DragDistribute { mode, slots }
                }
                UiCommand::InventoryDrop { whole_stack } => {
                    ClientToServer::InventoryDrop { whole_stack }
                }
                UiCommand::InventoryDropCursor { whole_stack } => {
                    ClientToServer::InventoryDropCursor { whole_stack }
                }
                UiCommand::InventoryClose => ClientToServer::InventoryClose,
                UiCommand::CreativeCatalog(action) => ClientToServer::CreativeCatalog { action },
                UiCommand::CreativeClearInventory => ClientToServer::CreativeClearInventory,
            };
            let _ = self.server.tx.send(msg);
        }
    }

    fn refresh_window_title(&mut self) {
        let title = self.player.status_title();
        if title != self.last_title {
            if let Some(window) = self.window.as_ref() {
                window.set_title(&title);
            }
            self.last_title = title;
        }
    }

    fn sync_with_server(&mut self, now: Instant) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };

        let desired_rd = self.ui.pause_render_distance();
        let rd_changed = desired_rd != self.active_render_distance;
        if rd_changed {
            self.active_render_distance = desired_rd;
            let view_dist = (desired_rd * CHUNK_SIZE as i32) as f32;
            renderer.fog_end = view_dist;
            renderer.fog_start = view_dist * 0.65;
            renderer.camera.z_far = view_dist + 64.0;
        }

        let player_cx = (self.player.body.pos.x / CHUNK_SIZE as f32).floor() as i32;
        let player_cz = (self.player.body.pos.z / CHUNK_SIZE as f32).floor() as i32;

        if rd_changed || self.last_player_chunk != Some((player_cx, player_cz)) {
            self.last_player_chunk = Some((player_cx, player_cz));
            let _ = self.server.tx.send(ClientToServer::UpdatePlayerChunk {
                cx: player_cx,
                cz: player_cz,
                render_distance: self.active_render_distance,
            });
        }

        // Send player torso center + look direction for drop attraction, pickup, and throwing.
        let aabb = self.player.body.aabb();
        let torso_center = (aabb.min + aabb.max) * 0.5;
        let forward = self.player.body.forward();
        let pose_changed = match self.last_sent_player_pose {
            Some((prev_pos, prev_fwd)) => {
                torso_center.distance_squared(prev_pos) > 0.0004
                    || forward.distance_squared(prev_fwd) > 0.001
            }
            None => true,
        };
        if pose_changed {
            self.last_sent_player_pose = Some((torso_center, forward));
            let _ = self.server.tx.send(ClientToServer::UpdatePlayerPos {
                pos: torso_center.to_array(),
                forward: forward.to_array(),
            });
        }

        let mut ingested_chunks = 0;
        let mut ingested_columns = 0;
        while ingested_chunks < MAX_CHUNKS_INGESTED_PER_FRAME {
            match self.server.rx.try_recv() {
                Ok(ServerToClient::ChunkLoaded(chunk)) => {
                    renderer.upload_chunk(*chunk);
                    ingested_chunks += 1;
                }
                Ok(ServerToClient::ColumnLoaded { cx, cz }) => {
                    renderer.mark_column_loaded(cx, cz);
                    ingested_columns += 1;
                }
                Ok(ServerToClient::ChunkUnloaded(pos)) => {
                    renderer.remove_chunk(pos);
                }
                Ok(ServerToClient::BlockChanged {
                    pos: [wx, wy, wz],
                    block_id,
                }) => {
                    renderer.set_block(wx, wy, wz, block_id);
                }
                Ok(ServerToClient::DropSpawned(snap)) => {
                    renderer.on_drop_spawned(snap);
                }
                Ok(ServerToClient::DropsUpdated(updates)) => {
                    renderer.on_drops_updated(&updates);
                }
                Ok(ServerToClient::DropsRemoved(ids)) => {
                    renderer.on_drops_removed(&ids);
                }
                Ok(ServerToClient::DropPickedUp { id, .. }) => {
                    renderer.on_drop_picked_up(id);
                }
                Ok(ServerToClient::MobSpawned(snap)) => {
                    renderer.on_mob_spawned(snap);
                }
                Ok(ServerToClient::MobsUpdated(updates)) => {
                    renderer.on_mobs_updated(&updates);
                }
                Ok(ServerToClient::MobsRemoved(ids)) => {
                    renderer.on_mobs_removed(&ids);
                }
                Ok(ServerToClient::GameModeChanged(mode)) => {
                    self.ui
                        .set_authoritative_game_mode(mode, self.window.as_deref());
                }
                Ok(ServerToClient::PlayerHealthChanged { health }) => {
                    self.ui.set_health(health);
                }
                Ok(ServerToClient::InventorySnapshot(snap)) => {
                    self.ui.apply_inventory_snapshot(snap);
                }
                Ok(ServerToClient::InventoryDelta {
                    deltas,
                    cursor,
                    selected_hotbar,
                    xp_total,
                    revision,
                }) => {
                    self.ui.apply_inventory_delta(
                        &deltas,
                        cursor,
                        selected_hotbar,
                        xp_total,
                        revision,
                    );
                }
                Ok(ServerToClient::CraftingOpened(state)) => {
                    // WHY: Release held movement/mouse keys when server opens a modal container.
                    self.player.clear_keys();
                    self.interactor.clear_inputs();
                    self.ui.open_crafting_table(state, self.window.as_deref());
                }
                Ok(ServerToClient::CraftingUpdated(state)) => {
                    self.ui.apply_crafting_state(state);
                }
                Ok(ServerToClient::CraftingClosed) => {
                    self.ui.on_crafting_closed(self.window.as_deref());
                }
                Ok(ServerToClient::ContainerOpened(state)) => {
                    // WHY: Release held movement/mouse keys when server opens a modal container.
                    self.player.clear_keys();
                    self.interactor.clear_inputs();
                    self.ui.open_container(state, self.window.as_deref());
                }
                Ok(ServerToClient::ContainerUpdated(state)) => {
                    self.ui.apply_container_state(state);
                }
                Ok(ServerToClient::ContainerClosed) => {
                    self.ui.on_container_closed(self.window.as_deref());
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }

        if ingested_chunks > 0 {
            self.telemetry.record_chunks_loaded(now, ingested_chunks);
        }
        if ingested_columns > 0 {
            self.telemetry.record_columns_loaded(now, ingested_columns);
        }

        renderer.flush_dirty_meshes(MAX_MESHES_PER_FRAME);
    }

    fn build_debug_metrics(&self, window: Option<&Window>) -> DebugMetrics {
        let (fps, frame_ms, frame_ms_min, frame_ms_max) = self.telemetry.frame_stats();
        let (window_size, scale_factor) = match window {
            Some(w) => {
                let s = w.inner_size();
                ([s.width, s.height], w.scale_factor() as f32)
            }
            None => ([0, 0], 1.0),
        };
        let target_block = self.interactor.target().map(|hit| {
            let name = self
                .renderer
                .as_ref()
                .and_then(|r| r.registry().name(hit.block_id))
                .unwrap_or("unknown")
                .to_owned();
            (hit.pos, hit.block_id, name)
        });
        DebugMetrics {
            fps,
            frame_ms,
            frame_ms_min,
            frame_ms_max,
            chunk_load_rate: self.telemetry.chunk_load_rate(),
            column_load_rate: self.telemetry.column_load_rate(),
            active_render_distance: self.active_render_distance,
            player_pos: self.player.body.pos,
            player_vel: self.player.body.vel,
            yaw: self.player.body.yaw,
            pitch: self.player.body.pitch,
            on_ground: self.player.body.on_ground,
            in_water: self.player.body.in_water,
            flying: self.player.body.flying,
            noclip: self.player.body.noclip,
            game_mode: self.ui.game_mode(),
            hotbar_slot: self.ui.hotbar_slot(),
            spectator_speed: self.player.spectator_speed(),
            target_block,
            rss_bytes: self.telemetry.rss_bytes(),
            cpu_system_pct: self.telemetry.cpu_system_pct(),
            cpu_cores_used: self.telemetry.cpu_cores_used(),
            cpu_core_count: self.telemetry.cpu_core_count(),
            window_size,
            scale_factor,
            render: RenderStats::default(),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let initial_title = self.player.status_title();
            let attrs = Window::default_attributes()
                .with_title(initial_title.clone())
                .with_inner_size(winit::dpi::LogicalSize::new(1024.0, 640.0));
            let window = Arc::new(event_loop.create_window(attrs).unwrap());
            let mut renderer = pollster::block_on(Renderer::new(window.clone()));
            let view_dist = (RENDER_DISTANCE * CHUNK_SIZE as i32) as f32;
            renderer.fog_end = view_dist;
            renderer.fog_start = view_dist * 0.65;
            renderer.camera.z_far = view_dist + 64.0;
            self.player.sync_camera(&mut renderer.camera);

            self.ui
                .init_gpu(&window, renderer.device(), renderer.surface_format());
            self.ui.init_catalog(renderer.registry(), renderer.items());

            self.window = Some(window);
            self.renderer = Some(renderer);
            self.sync_ui_state();
            self.last_title = initial_title;
            self.last_frame = Instant::now();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match &event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::Focused(false) => {
                self.player.clear_keys();
                self.interactor.clear_inputs();
                self.ui.on_focus_lost(self.window.as_deref());
                return;
            }
            WindowEvent::Resized(new_size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(*new_size);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let raw_dt = (now - self.last_frame).as_secs_f32();
                let dt = raw_dt.min(0.1);
                self.last_frame = now;

                self.telemetry.record_frame(now, raw_dt);
                self.sync_with_server(now);
                self.sync_ui_state();

                let game_mode = self.ui.game_mode();
                let active_hotbar_slot = self.ui.hotbar_slot();
                let active_stack = self.ui.inventory().selected_stack();
                let active_block_id = self.ui.active_block_id();

                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.advance_drops(dt);
                    renderer.advance_mobs(dt);
                    let fall_damage = self.player.update(dt, renderer.world());
                    if fall_damage > 0 {
                        let _ = self
                            .server
                            .tx
                            .send(ClientToServer::TakeDamage { amount: fall_damage });
                    }
                    self.player.sync_camera(&mut renderer.camera);

                    let actions = self.interactor.update(
                        dt,
                        renderer.camera.position,
                        renderer.camera.forward(),
                        renderer.world(),
                        renderer.registry(),
                        renderer.items(),
                        game_mode,
                        active_hotbar_slot,
                        active_stack,
                        active_block_id,
                        self.player.is_sneaking(),
                    );

                    for action in actions {
                        match action {
                            InteractionAction::StartMining { pos } => {
                                let _ = self.server.tx.send(ClientToServer::StartMining { pos });
                            }
                            InteractionAction::CancelMining => {
                                let _ = self.server.tx.send(ClientToServer::CancelMining);
                            }
                            InteractionAction::BreakBlock { pos } => {
                                let _ = self.server.tx.send(ClientToServer::BreakBlock { pos });
                            }
                            InteractionAction::PlaceBlock { pos } => {
                                let aabb = self.player.body.aabb();
                                let _ = self.server.tx.send(ClientToServer::PlaceBlock {
                                    pos,
                                    player_aabb_min: aabb.min.to_array(),
                                    player_aabb_max: aabb.max.to_array(),
                                });
                            }
                            InteractionAction::InteractBlock { pos } => {
                                let _ = self.server.tx.send(ClientToServer::InteractBlock { pos });
                            }
                            InteractionAction::PickBlock { block_id } => {
                                let _ = self.server.tx.send(ClientToServer::PickBlock { block_id });
                            }
                        }
                    }

                    let progress = self.interactor.mining_progress();
                    let highlight = self.interactor.target().map(|hit| (hit.pos, progress));
                    renderer.set_target_highlight(highlight);
                    self.ui.set_mining_progress(progress);
                }

                self.refresh_window_title();

                let mut metrics = self.build_debug_metrics(self.window.as_deref());
                let mut rendered = false;
                if let (Some(window), Some(renderer)) =
                    (self.window.as_ref(), self.renderer.as_mut())
                {
                    match renderer.render(window, &mut self.ui, &mut metrics) {
                        Ok(_) => {}
                        Err(wgpu::SurfaceError::Lost) => {
                            renderer.resize(window.inner_size());
                        }
                        Err(wgpu::SurfaceError::OutOfMemory) => event_loop.exit(),
                        Err(e) => eprintln!("Render error: {e:?}"),
                    }
                    rendered = true;
                }

                if rendered {
                    // WHY: Flush UI commands after releasing the `self.window`/`self.renderer` borrows.
                    self.flush_ui_commands();
                    if self.ui.take_quit_requested() {
                        event_loop.exit();
                        return;
                    }
                    if let Some(window) = self.window.as_ref() {
                        window.request_redraw();
                    }
                }
                return;
            }
            _ => {}
        }

        let Some(window) = self.window.clone() else {
            return;
        };

        let target = self.ui.handle_window_event(&window, &event);
        self.sync_ui_state();

        match event {
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                if let PhysicalKey::Code(code) = key_event.physical_key {
                    let pressed = key_event.state == ElementState::Pressed;
                    match target {
                        InputTarget::Game => self.player.set_key(code, pressed, key_event.repeat),
                        InputTarget::Ui => {
                            self.player.clear_keys();
                            self.interactor.clear_inputs();
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => match target {
                InputTarget::Game => {
                    let pressed = state == ElementState::Pressed;
                    if pressed && button == winit::event::MouseButton::Left
                        && let Some(renderer) = self.renderer.as_ref()
                        && let Some((mob_id, mob_dist)) = renderer.raycast_mob(
                            renderer.camera.position,
                            renderer.camera.forward(),
                            interaction::REACH_DISTANCE,
                        )
                        && self
                            .interactor
                            .target()
                            .is_none_or(|hit| mob_dist < hit.distance)
                    {
                        let _ = self.server.tx.send(ClientToServer::AttackMob { id: mob_id });
                        return;
                    }
                    self.interactor.set_mouse_button(button, pressed);
                }
                InputTarget::Ui => {
                    self.interactor.clear_inputs();
                }
            },
            _ => {
                if target == InputTarget::Ui {
                    self.player.clear_keys();
                    self.interactor.clear_inputs();
                }
            }
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event
            && let Some((mdx, mdy)) = self.ui.filter_mouse_motion(dx, dy)
        {
            self.player.handle_mouse_delta(mdx, mdy);
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new();
    event_loop.run_app(&mut app).unwrap();
}
