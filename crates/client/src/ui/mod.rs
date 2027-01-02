mod chat;
mod containers;
mod debug_overlay;
mod hud;
mod icons;
mod inventory_screen;
mod overlays;
mod pause;

use std::collections::HashMap;
use std::time::Instant;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window};
use world::{
    BlockRegistry, ContainerSlot, ContainerSnapshot, CraftingSnapshot, CreativeCatalogAction,
    DEFAULT_BLOCK_MAX_STACK, DragDistributeMode, GameMode, InventorySnapshot, ItemKind,
    ItemRegistry, PlayerInventory, SMELTING_JSON_PATH, SlotClickAction, SlotDelta, SlotStack,
    SmeltingTable,
};

use crate::telemetry::DebugMetrics;
use icons::UiIcons;

pub const HOTBAR_SLOTS: u8 = world::HOTBAR_SLOTS as u8;
/// Accumulated vertical trackpad pixels needed to advance one hotbar slot on macOS.
const PIXEL_SCROLL_STEP: f32 = 24.0;
const MAX_CHAT_MESSAGES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputTarget {
    Game,
    Ui,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveScreen {
    None,
    Pause,
    Inventory,
    CraftingTable,
    Container,
    Chat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreativeTab {
    All,
    Blocks,
    Items,
}

/// Outbound authoritative requests produced by HUD/menu interactions for `App` to forward to server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiCommand {
    SetGameMode(GameMode),
    SelectHotbarSlot(u8),
    InventoryClick {
        slot: u8,
        action: SlotClickAction,
    },
    CraftingClickInput {
        slot: u8,
        action: SlotClickAction,
    },
    CraftingClickOutput {
        action: SlotClickAction,
    },
    ContainerClick {
        slot: u8,
        action: SlotClickAction,
    },
    DragDistribute {
        mode: DragDistributeMode,
        slots: Vec<ContainerSlot>,
    },
    InventoryDrop {
        whole_stack: bool,
    },
    InventoryDropCursor {
        whole_stack: bool,
    },
    InventoryClose,
    CreativeCatalog(CreativeCatalogAction),
    CreativeClearInventory,
}

/// Client-local preview state while dragging a held cursor stack across container slots.
#[derive(Clone, Debug)]
pub struct DragDistributeState {
    pub mode: DragDistributeMode,
    pub kind: ItemKind,
    pub slots: Vec<ContainerSlot>,
}

pub struct ChatMessage {
    pub text: String,
    pub is_command: bool,
    pub timestamp: Instant,
}

/// Pure UI state decoupled from `EguiBackend` so `egui_ctx.run` can mutate state cleanly.
pub struct UiState {
    pub cursor_locked: bool,
    pub active_screen: ActiveScreen,
    pub debug_open: bool,
    pub game_mode: GameMode,
    /// Client-side mirror of the server-authoritative 36-slot inventory, cursor, and XP.
    pub inventory: PlayerInventory,
    /// Client-side mirror of the active 2x2 or 3x3 crafting grid and live output slot.
    pub crafting: CraftingSnapshot,
    /// Client-side mirror of the active unified container (Chest, Furnace, workstations, future Villager).
    pub container: Option<ContainerSnapshot>,
    /// Client-side copy of smelting & fuel rules used for accurate slot/drag previews.
    pub smelting: SmeltingTable,
    /// Cached per-kind max stack sizes used for accurate client-side drag-distribute previews.
    pub max_stacks: HashMap<ItemKind, u8>,
    pub drag_distribute: Option<DragDistributeState>,
    pub icons: UiIcons,
    pub active_item_name: String,
    pub mining_progress: f32,
    pub scroll_pixel_accum: f32,
    pub ctrl_held: bool,
    /// Creative catalog filter state.
    pub creative_search: String,
    pub creative_tab: CreativeTab,
    /// Visual-only dummy Survival HUD stats (not wired to damage/food/XP bar yet).
    pub dummy_health: u8,
    pub dummy_hunger: u8,
    pub dummy_xp_level: u32,
    pub dummy_xp_progress: f32,
    /// Pause screen render distance control (UI-local only; not connected to streaming yet).
    pub pause_render_distance: i32,
    /// Local chat & command terminal state.
    pub chat_log: Vec<ChatMessage>,
    pub chat_input: String,
    pub chat_focus_pending: bool,
    pub chat_history: Vec<String>,
    pub chat_history_cursor: Option<usize>,
    pub pending_commands: Vec<UiCommand>,
    pub quit_requested: bool,
}

impl UiState {
    #[inline]
    pub fn max_stack(&self, kind: ItemKind) -> u8 {
        self.max_stacks
            .get(&kind)
            .copied()
            .unwrap_or(DEFAULT_BLOCK_MAX_STACK)
    }
}

struct EguiBackend {
    ctx: egui::Context,
    winit_state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
}

/// UI / Input "cover" layer sitting above the 3D world renderer.
/// Owns input focus routing (game vs. menus), egui rendering, HUD state, and overlays.
pub struct UiOverlay {
    state: UiState,
    egui: Option<EguiBackend>,
}

impl UiOverlay {
    pub fn new(initial_render_distance: i32) -> Self {
        Self {
            state: UiState {
                cursor_locked: false,
                active_screen: ActiveScreen::None,
                debug_open: false,
                // Start in Creative so spawning at y=165 hovers safely until you double-tap Space or press M.
                game_mode: GameMode::Creative,
                inventory: PlayerInventory::new(),
                crafting: CraftingSnapshot::empty_2x2(),
                container: None,
                smelting: SmeltingTable::empty(),
                max_stacks: HashMap::new(),
                drag_distribute: None,
                icons: UiIcons::default(),
                active_item_name: String::new(),
                mining_progress: 0.0,
                scroll_pixel_accum: 0.0,
                ctrl_held: false,
                creative_search: String::new(),
                creative_tab: CreativeTab::All,
                dummy_health: 20,
                dummy_hunger: 20,
                dummy_xp_level: 7,
                dummy_xp_progress: 0.42,
                pause_render_distance: initial_render_distance,
                chat_log: vec![ChatMessage {
                    text: "VoxelCraft ready. LMB: Break, RMB: Place, MMB: Pick, E: Inv, Q: Drop, M: Mode, F3: Debug.".to_owned(),
                    is_command: true,
                    timestamp: Instant::now(),
                }],
                chat_input: String::new(),
                chat_focus_pending: false,
                chat_history: Vec::new(),
                chat_history_cursor: None,
                pending_commands: Vec::new(),
                quit_requested: false,
            },
            egui: None,
        }
    }

    /// Initializes the `egui-winit` and `egui-wgpu` overlay pipeline once the window and device exist.
    pub fn init_gpu(
        &mut self,
        window: &Window,
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
    ) {
        let ctx = egui::Context::default();
        let max_tex = device.limits().max_texture_dimension_2d as usize;
        let winit_state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            None,
            Some(max_tex),
        );
        let renderer = egui_wgpu::Renderer::new(device, surface_format, None, 1, false);
        self.egui = Some(EguiBackend {
            ctx,
            winit_state,
            renderer,
        });
    }

    /// Loads block & item icons and builds the ordered Creative catalog once GPU + registries exist.
    pub fn init_catalog(&mut self, blocks: &BlockRegistry, items: &ItemRegistry) {
        self.state.smelting = SmeltingTable::load_from_file(SMELTING_JSON_PATH, blocks, items);
        if let Some(egui) = self.egui.as_ref() {
            self.state.icons = UiIcons::load(&egui.ctx, blocks, items);
            self.state.max_stacks = self
                .state
                .icons
                .catalog
                .iter()
                .map(|entry| (entry.kind, entry.kind.max_stack(items)))
                .collect();
            self.refresh_active_item_name();
        }
    }

    pub fn game_mode(&self) -> GameMode {
        self.state.game_mode
    }

    /// Returns the 0-indexed active hotbar slot (`0..=8` for item bar `1..=9`).
    pub fn hotbar_slot(&self) -> u8 {
        self.state.inventory.selected_hotbar()
    }

    pub fn active_block_id(&self) -> u8 {
        self.state.inventory.selected_block_id()
    }

    pub fn apply_inventory_snapshot(&mut self, snap: InventorySnapshot) {
        self.state.inventory.apply_snapshot(snap);
        self.refresh_active_item_name();
    }

    pub fn apply_inventory_delta(
        &mut self,
        deltas: &[SlotDelta],
        cursor: Option<SlotStack>,
        selected_hotbar: Option<u8>,
        xp_total: u64,
        revision: u32,
    ) {
        self.state
            .inventory
            .apply_delta(deltas, cursor, selected_hotbar, xp_total, revision);
        self.refresh_active_item_name();
    }

    pub fn open_crafting_table(&mut self, state: CraftingSnapshot, window: Option<&Window>) {
        self.state.crafting = state;
        self.state.container = None;
        self.state.drag_distribute = None;
        self.state.active_screen = ActiveScreen::CraftingTable;
        self.set_cursor_locked(false, window);
    }

    pub fn apply_crafting_state(&mut self, state: CraftingSnapshot) {
        self.state.crafting = state;
    }

    pub fn on_crafting_closed(&mut self, window: Option<&Window>) {
        self.state.crafting = CraftingSnapshot::empty_2x2();
        self.state.drag_distribute = None;
        if self.state.active_screen == ActiveScreen::CraftingTable {
            self.state.active_screen = ActiveScreen::None;
            self.set_cursor_locked(true, window);
        }
    }

    pub fn open_container(&mut self, state: ContainerSnapshot, window: Option<&Window>) {
        self.state.container = Some(state);
        self.state.drag_distribute = None;
        self.state.active_screen = ActiveScreen::Container;
        self.set_cursor_locked(false, window);
    }

    pub fn apply_container_state(&mut self, state: ContainerSnapshot) {
        self.state.container = Some(state);
    }

    pub fn on_container_closed(&mut self, window: Option<&Window>) {
        self.state.container = None;
        self.state.drag_distribute = None;
        if self.state.active_screen == ActiveScreen::Container {
            self.state.active_screen = ActiveScreen::None;
            self.set_cursor_locked(true, window);
        }
    }

    pub fn set_authoritative_game_mode(&mut self, mode: GameMode, window: Option<&Window>) {
        self.state.game_mode = mode;
        self.state.drag_distribute = None;
        if mode == GameMode::Spectator
            && matches!(
                self.state.active_screen,
                ActiveScreen::Inventory | ActiveScreen::CraftingTable | ActiveScreen::Container
            )
        {
            self.state.active_screen = ActiveScreen::None;
            self.state.crafting = CraftingSnapshot::empty_2x2();
            self.state.container = None;
            self.state.pending_commands.push(UiCommand::InventoryClose);
            self.set_cursor_locked(true, window);
        }
    }

    pub fn take_commands(&mut self) -> Vec<UiCommand> {
        std::mem::take(&mut self.state.pending_commands)
    }

    pub fn set_mining_progress(&mut self, progress: f32) {
        self.state.mining_progress = progress.clamp(0.0, 1.0);
    }

    pub fn take_quit_requested(&mut self) -> bool {
        let q = self.state.quit_requested;
        self.state.quit_requested = false;
        q
    }

    pub fn on_focus_lost(&mut self, window: Option<&Window>) {
        self.state.ctrl_held = false;
        self.state.drag_distribute = None;
        self.set_cursor_locked(false, window);
    }

    fn refresh_active_item_name(&mut self) {
        self.state.active_item_name = self
            .state
            .inventory
            .selected_stack()
            .map(|s| self.state.icons.display_name(s.kind).to_owned())
            .unwrap_or_default();
    }

    /// Routes `winit` window events between modal `egui` overlays and gameplay controls.
    pub fn handle_window_event(&mut self, window: &Window, event: &WindowEvent) -> InputTarget {
        match event {
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                let pressed = key_event.state == ElementState::Pressed;
                let repeat = key_event.repeat;
                let code = match key_event.physical_key {
                    PhysicalKey::Code(c) => Some(c),
                    _ => None,
                };

                if matches!(code, Some(KeyCode::ControlLeft | KeyCode::ControlRight)) {
                    self.state.ctrl_held = pressed;
                }

                match self.state.active_screen {
                    ActiveScreen::None => {
                        if let Some(code) = code {
                            if pressed && !repeat {
                                match code {
                                    KeyCode::F3 => {
                                        self.state.debug_open = !self.state.debug_open;
                                        // Keep held movement keys active when toggling F3 mid-flight.
                                        return InputTarget::Game;
                                    }
                                    KeyCode::Escape => {
                                        self.open_screen(ActiveScreen::Pause, window);
                                        return InputTarget::Ui;
                                    }
                                    KeyCode::KeyE => {
                                        // WHY: Spectator mode cannot mutate inventory or catalog.
                                        if self.state.game_mode != GameMode::Spectator {
                                            self.open_screen(ActiveScreen::Inventory, window);
                                            return InputTarget::Ui;
                                        }
                                    }
                                    KeyCode::KeyQ => {
                                        if self.state.game_mode != GameMode::Spectator {
                                            self.state.pending_commands.push(
                                                UiCommand::InventoryDrop {
                                                    whole_stack: self.state.ctrl_held,
                                                },
                                            );
                                        }
                                    }
                                    KeyCode::KeyT => {
                                        self.open_chat("", window);
                                        return InputTarget::Ui;
                                    }
                                    KeyCode::Slash => {
                                        self.open_chat("/", window);
                                        return InputTarget::Ui;
                                    }
                                    KeyCode::KeyM => {
                                        let next = self.state.game_mode.cycle();
                                        self.state.game_mode = next;
                                        self.state
                                            .pending_commands
                                            .push(UiCommand::SetGameMode(next));
                                    }
                                    KeyCode::Digit1 => self.select_hotbar_slot(0),
                                    KeyCode::Digit2 => self.select_hotbar_slot(1),
                                    KeyCode::Digit3 => self.select_hotbar_slot(2),
                                    KeyCode::Digit4 => self.select_hotbar_slot(3),
                                    KeyCode::Digit5 => self.select_hotbar_slot(4),
                                    KeyCode::Digit6 => self.select_hotbar_slot(5),
                                    KeyCode::Digit7 => self.select_hotbar_slot(6),
                                    KeyCode::Digit8 => self.select_hotbar_slot(7),
                                    KeyCode::Digit9 => self.select_hotbar_slot(8),
                                    _ => {}
                                }
                            }
                        }
                        InputTarget::Game
                    }
                    ActiveScreen::Pause => {
                        if pressed && !repeat && code == Some(KeyCode::Escape) {
                            self.close_screen_and_lock(window);
                            return InputTarget::Ui;
                        }
                        self.forward_to_egui(window, event);
                        InputTarget::Ui
                    }
                    ActiveScreen::Inventory => {
                        let typing_in_search = self
                            .egui
                            .as_ref()
                            .is_some_and(|e| e.ctx.wants_keyboard_input());
                        if pressed && !repeat {
                            if code == Some(KeyCode::Escape)
                                || (code == Some(KeyCode::KeyE) && !typing_in_search)
                            {
                                self.close_inventory_and_lock(window);
                                return InputTarget::Ui;
                            }
                        }
                        self.forward_to_egui(window, event);
                        InputTarget::Ui
                    }
                    ActiveScreen::CraftingTable | ActiveScreen::Container => {
                        let typing = self
                            .egui
                            .as_ref()
                            .is_some_and(|e| e.ctx.wants_keyboard_input());
                        if pressed
                            && !repeat
                            && (code == Some(KeyCode::Escape)
                                || (code == Some(KeyCode::KeyE) && !typing))
                        {
                            self.close_inventory_and_lock(window);
                            return InputTarget::Ui;
                        }
                        self.forward_to_egui(window, event);
                        InputTarget::Ui
                    }
                    ActiveScreen::Chat => {
                        if pressed {
                            match code {
                                Some(KeyCode::Escape) if !repeat => {
                                    self.state.chat_input.clear();
                                    self.state.chat_history_cursor = None;
                                    self.close_screen_and_lock(window);
                                    return InputTarget::Ui;
                                }
                                Some(KeyCode::Enter | KeyCode::NumpadEnter) if !repeat => {
                                    self.submit_chat();
                                    self.close_screen_and_lock(window);
                                    return InputTarget::Ui;
                                }
                                Some(KeyCode::ArrowUp) => {
                                    self.step_chat_history(-1);
                                    return InputTarget::Ui;
                                }
                                Some(KeyCode::ArrowDown) => {
                                    self.step_chat_history(1);
                                    return InputTarget::Ui;
                                }
                                _ => {}
                            }
                        }
                        self.forward_to_egui(window, event);
                        InputTarget::Ui
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if self.state.active_screen != ActiveScreen::None {
                    self.forward_to_egui(window, event);
                    return InputTarget::Ui;
                }
                if !self.state.cursor_locked {
                    if *button == MouseButton::Left && *state == ElementState::Pressed {
                        self.set_cursor_locked(true, Some(window));
                    }
                    // WHY: Consume all mouse clicks while unlocked so the capture click
                    // never breaks or places a block immediately on focus regain.
                    return InputTarget::Ui;
                }
                InputTarget::Game
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.state.active_screen != ActiveScreen::None {
                    self.forward_to_egui(window, event);
                    return InputTarget::Ui;
                }
                self.handle_mouse_wheel(*delta);
                InputTarget::Game
            }
            WindowEvent::CursorMoved { .. }
            | WindowEvent::ModifiersChanged(_)
            | WindowEvent::Ime(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Resized(_) => {
                // Keep egui pointer, scale, and modifier state synchronized whenever unlocked or in a menu.
                if self.state.active_screen != ActiveScreen::None
                    || !self.state.cursor_locked
                    || matches!(
                        event,
                        WindowEvent::ModifiersChanged(_)
                            | WindowEvent::ScaleFactorChanged{ .. }
                            | WindowEvent::Resized(_)
                    )
                {
                    self.forward_to_egui(window, event);
                }
                if self.state.active_screen == ActiveScreen::None {
                    InputTarget::Game
                } else {
                    InputTarget::Ui
                }
            }
            _ => {
                if self.state.active_screen == ActiveScreen::None {
                    InputTarget::Game
                } else {
                    InputTarget::Ui
                }
            }
        }
    }

    pub fn filter_mouse_motion(&self, dx: f64, dy: f64) -> Option<(f64, f64)> {
        if self.state.cursor_locked && self.state.active_screen == ActiveScreen::None {
            Some((dx, dy))
        } else {
            None
        }
    }

    /// Second render pass (no depth test) rendering HUD, crosshair, F3 debug, chat, inventory, and pause.
    pub fn render_pass(
        &mut self,
        window: &Window,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        surface_view: &wgpu::TextureView,
        size_in_pixels: [u32; 2],
        metrics: &DebugMetrics,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(egui) = self.egui.as_mut() else {
            return Vec::new();
        };

        let raw_input = egui.winit_state.take_egui_input(window);
        let state = &mut self.state;
        let mut actions = overlays::OverlayActions::default();

        let full_output = egui.ctx.run(raw_input, |ctx| {
            let show_crosshair = state.active_screen == ActiveScreen::None;
            hud::draw_hud(ctx, state, metrics, show_crosshair);

            if state.debug_open {
                overlays::draw_debug_overlay(ctx, state, metrics);
            }

            overlays::draw_chat_overlay(ctx, state);

            match state.active_screen {
                ActiveScreen::None | ActiveScreen::Chat => {}
                ActiveScreen::Inventory => {
                    actions = overlays::draw_inventory_overlay(ctx, state);
                }
                ActiveScreen::CraftingTable => {
                    actions = overlays::draw_crafting_table_overlay(ctx, state);
                }
                ActiveScreen::Container => {
                    actions = containers::draw_container_overlay(ctx, state);
                }
                ActiveScreen::Pause => {
                    actions = overlays::draw_pause_overlay(ctx, state);
                }
            }
        });

        egui.winit_state
            .handle_platform_output(window, full_output.platform_output);

        let paint_jobs = egui
            .ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels,
            pixels_per_point: full_output.pixels_per_point,
        };

        for (id, delta) in &full_output.textures_delta.set {
            egui.renderer.update_texture(device, queue, *id, delta);
        }

        let extra_cmds = egui.renderer.update_buffers(
            device,
            queue,
            encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("UI Overlay Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: surface_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                })
                .forget_lifetime();

            egui.renderer
                .render(&mut pass, &paint_jobs, &screen_descriptor);
        }

        for id in &full_output.textures_delta.free {
            egui.renderer.free_texture(id);
        }

        if actions.resume_game {
            if matches!(
                self.state.active_screen,
                ActiveScreen::Inventory | ActiveScreen::CraftingTable | ActiveScreen::Container
            ) {
                self.close_inventory_and_lock(window);
            } else {
                self.close_screen_and_lock(window);
            }
        }
        if actions.quit_game {
            self.state.quit_requested = true;
        }

        extra_cmds
    }

    fn forward_to_egui(&mut self, window: &Window, event: &WindowEvent) {
        if let Some(egui) = self.egui.as_mut() {
            let _ = egui.winit_state.on_window_event(window, event);
        }
    }

    fn open_screen(&mut self, screen: ActiveScreen, window: &Window) {
        self.state.drag_distribute = None;
        self.state.active_screen = screen;
        self.set_cursor_locked(false, Some(window));
    }

    fn open_chat(&mut self, initial_text: &str, window: &Window) {
        self.state.active_screen = ActiveScreen::Chat;
        self.state.chat_input.clear();
        self.state.chat_input.push_str(initial_text);
        self.state.chat_history_cursor = None;
        // WHY: Opening T or '/' is consumed here and never forwarded to egui so it won't double-insert.
        self.state.chat_focus_pending = true;
        self.set_cursor_locked(false, Some(window));
    }

    fn close_screen_and_lock(&mut self, window: &Window) {
        self.state.drag_distribute = None;
        self.state.active_screen = ActiveScreen::None;
        self.set_cursor_locked(true, Some(window));
    }

    fn close_inventory_and_lock(&mut self, window: &Window) {
        self.state.container = None;
        self.state.pending_commands.push(UiCommand::InventoryClose);
        self.close_screen_and_lock(window);
    }

    fn select_hotbar_slot(&mut self, slot: u8) {
        let clamped = slot.min(HOTBAR_SLOTS - 1);
        if self.state.inventory.select_hotbar(clamped) {
            self.refresh_active_item_name();
            self.state
                .pending_commands
                .push(UiCommand::SelectHotbarSlot(clamped));
        }
    }

    fn submit_chat(&mut self) {
        let trimmed = self.state.chat_input.trim().to_owned();
        self.state.chat_input.clear();
        self.state.chat_history_cursor = None;

        if trimmed.is_empty() {
            return;
        }

        self.state.chat_history.push(trimmed.clone());
        let is_command = trimmed.starts_with('/');
        let text = if is_command {
            format!("[Cmd] {trimmed}  (server backend not linked yet)")
        } else {
            format!("<Player> {trimmed}")
        };
        self.state.chat_log.push(ChatMessage {
            text,
            is_command,
            timestamp: Instant::now(),
        });
        if self.state.chat_log.len() > MAX_CHAT_MESSAGES {
            let overflow = self.state.chat_log.len() - MAX_CHAT_MESSAGES;
            self.state.chat_log.drain(0..overflow);
        }
    }

    fn step_chat_history(&mut self, delta: i32) {
        if self.state.chat_history.is_empty() {
            return;
        }
        let len = self.state.chat_history.len();
        let next = match self.state.chat_history_cursor {
            None if delta < 0 => Some(len - 1),
            None => None,
            Some(idx) if delta < 0 => Some(idx.saturating_sub(1)),
            Some(idx) => {
                if idx + 1 < len {
                    Some(idx + 1)
                } else {
                    None
                }
            }
        };
        self.state.chat_history_cursor = next;
        match next {
            Some(idx) => {
                self.state.chat_input = self.state.chat_history[idx].clone();
            }
            None => {
                self.state.chat_input.clear();
            }
        }
        self.state.chat_focus_pending = true;
    }

    fn handle_mouse_wheel(&mut self, delta: MouseScrollDelta) {
        let steps = match delta {
            MouseScrollDelta::LineDelta(_, y) => {
                self.state.scroll_pixel_accum = 0.0;
                if y > 0.0 {
                    y.ceil() as i32
                } else if y < 0.0 {
                    y.floor() as i32
                } else {
                    0
                }
            }
            MouseScrollDelta::PixelDelta(pos) => {
                self.state.scroll_pixel_accum += pos.y as f32;
                let whole = (self.state.scroll_pixel_accum / PIXEL_SCROLL_STEP).trunc() as i32;
                self.state.scroll_pixel_accum -= whole as f32 * PIXEL_SCROLL_STEP;
                whole
            }
        };

        if steps != 0 {
            self.step_hotbar(steps);
        }
    }

    fn step_hotbar(&mut self, steps: i32) {
        let cur = self.state.inventory.selected_hotbar() as i32;
        let max_idx = (HOTBAR_SLOTS - 1) as i32;
        // WHY: Clamp in Spectator so scrolling past 32 b/s (slot 9) doesn't abruptly
        // wrap to 0.5x speed (slot 1); wrap normally in Creative/Survival.
        let next = if self.state.game_mode == GameMode::Spectator {
            (cur + steps).clamp(0, max_idx)
        } else {
            (cur + steps).rem_euclid(HOTBAR_SLOTS as i32)
        };
        self.select_hotbar_slot(next as u8);
    }

    fn set_cursor_locked(&mut self, locked: bool, window: Option<&Window>) {
        self.state.cursor_locked = locked;
        if let Some(window) = window {
            if locked {
                let _ = window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
                window.set_cursor_visible(false);
            } else {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                window.set_cursor_visible(true);
            }
        }
    }
}
