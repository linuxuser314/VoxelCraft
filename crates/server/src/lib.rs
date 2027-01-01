use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use world::{
    Aabb, BLOCK_AIR, BLOCK_BEDROCK, BLOCKS_JSON_PATH, BlockInteraction, BlockRegistry, ChunkData,
    ChunkPos, ContainerAction, ContainerData, ContainerKind, ContainerSlot, ContainerSnapshot,
    CraftingGrid, CraftingMode, CraftingSnapshot, CreativeCatalogAction,
    DROP_DEFAULT_PICKUP_DELAY, DROP_THROW_PICKUP_DELAY, DragDistributeMode, DropKind, DropPool,
    DropSnapshot, DropTable, DropUpdate, GameMode, ITEMS_JSON_PATH, InventoryPickupAdapter,
    InventorySnapshot, ItemKind, ItemRegistry, PlayerInventory, RECIPES_JSON_PATH, RecipeRegistry,
    SMELTING_JSON_PATH, SlotClickAction, SlotDelta, SlotStack, SmeltingTable, SpawnOutcome,
    VoxelSample, WORLD_HEIGHT_CHUNKS, World, dedup_slot_deltas, is_block_solid,
};

const MAX_COLUMNS_PER_TICK: usize = 16;
const UNLOAD_HYSTERESIS: i32 = 2;
const SERVER_TICK_DT: f32 = 0.05; // 20 TPS fixed simulation timestep
const SERVER_TICK_DURATION: Duration = Duration::from_millis(50);
const MAX_CATCHUP_TICKS: usize = 4;

pub enum ClientToServer {
    UpdatePlayerChunk {
        cx: i32,
        cz: i32,
        render_distance: i32,
    },
    /// Authoritative torso center + look direction for drop attraction, pickup, and throwing.
    UpdatePlayerPos {
        pos: [f32; 3],
        forward: [f32; 3],
    },
    SetGameMode {
        game_mode: GameMode,
    },
    SelectHotbarSlot {
        slot: u8,
    },
    BreakBlock {
        pos: [i32; 3],
    },
    /// Places the block currently held in the server-authoritative active hotbar slot.
    PlaceBlock {
        pos: [i32; 3],
        player_aabb_min: [f32; 3],
        player_aabb_max: [f32; 3],
    },
    /// Right-click interaction with a block carrying a non-`None` `interact` entry in `blocks.json`.
    InteractBlock {
        pos: [i32; 3],
    },
    PickBlock {
        block_id: u8,
    },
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
    // KEEP: Non-slot container action channel for future Villager trades / enchanting picks.
    ContainerAction {
        action: ContainerAction,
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
    CreativeCatalog {
        action: CreativeCatalogAction,
    },
    CreativeClearInventory,
    Shutdown,
}

pub enum ServerToClient {
    ChunkLoaded(Box<ChunkData>),
    ColumnLoaded { cx: i32, cz: i32 },
    ChunkUnloaded(ChunkPos),
    BlockChanged { pos: [i32; 3], block_id: u8 },
    DropSpawned(DropSnapshot),
    DropsUpdated(Vec<DropUpdate>),
    DropsRemoved(Vec<u64>),
    DropPickedUp { id: u64, kind: DropKind, count: u16 },
    GameModeChanged(GameMode),
    InventorySnapshot(InventorySnapshot),
    InventoryDelta {
        deltas: Vec<SlotDelta>,
        cursor: Option<SlotStack>,
        /// Only `Some` when the server actively changed the selected hotbar slot (e.g. pick-block).
        selected_hotbar: Option<u8>,
        xp_total: u64,
        revision: u32,
    },
    CraftingOpened(CraftingSnapshot),
    CraftingUpdated(CraftingSnapshot),
    CraftingClosed,
    ContainerOpened(ContainerSnapshot),
    ContainerUpdated(ContainerSnapshot),
    ContainerClosed,
}

pub struct ServerHandle {
    pub tx: Sender<ClientToServer>,
    pub rx: Receiver<ServerToClient>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(ClientToServer::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Spawns the local authoritative server on a dedicated background thread.
pub fn spawn_local_server(seed: u32) -> ServerHandle {
    let (c2s_tx, c2s_rx) = mpsc::channel();
    let (s2c_tx, s2c_rx) = mpsc::channel();

    let handle = thread::Builder::new()
        .name("voxel-server".into())
        .spawn(move || run_server_loop(seed, c2s_rx, s2c_tx))
        .expect("Failed to spawn local server thread");

    ServerHandle {
        tx: c2s_tx,
        rx: s2c_rx,
        thread: Some(handle),
    }
}

enum OpenContainer {
    /// Backed by `ServerState::containers[&pos]` (Chest, Furnace, BrewingStand).
    Persistent { pos: [i32; 3] },
    /// Ephemeral session container (EnchantingTable, Anvil); returns items on close.
    Transient { pos: [i32; 3], data: ContainerData },
}

impl OpenContainer {
    #[inline]
    fn pos(&self) -> [i32; 3] {
        match *self {
            Self::Persistent { pos } | Self::Transient { pos, .. } => pos,
        }
    }
}

struct ServerState {
    registry: BlockRegistry,
    items: ItemRegistry,
    recipes: RecipeRegistry,
    smelting: SmeltingTable,
    drop_table: DropTable,
    world: World,
    drops: DropPool,
    inventory: PlayerInventory,
    crafting: CraftingGrid,
    crafting_mode: CraftingMode,
    // KEEP: Retained in memory across chunk unloads until disk chunk serialization is added.
    containers: FxHashMap<[i32; 3], ContainerData>,
    open_container: Option<OpenContainer>,
    player_chunk: Option<(i32, i32)>,
    player_pos: Option<Vec3>,
    player_forward: Vec3,
    player_game_mode: GameMode,
    render_distance: i32,
    rng_state: u64,
}

impl ServerState {
    /// Fast deterministic splitmix64 step in `[0.0, 1.0)` for drop pop velocities and bob phases.
    fn next_f32(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn send_inventory_delta(
        &self,
        deltas: Vec<SlotDelta>,
        selected_hotbar: Option<u8>,
        tx: &Sender<ServerToClient>,
    ) {
        let _ = tx.send(ServerToClient::InventoryDelta {
            deltas,
            cursor: self.inventory.cursor(),
            selected_hotbar,
            xp_total: self.inventory.xp_total(),
            revision: self.inventory.revision(),
        });
    }

    fn spawn_drop_pop(
        &mut self,
        kind: DropKind,
        center: Vec3,
        count: u16,
        tx: &Sender<ServerToClient>,
    ) {
        let vx = (self.next_f32() * 2.0 - 1.0) * 1.4;
        let vy = 2.4 + self.next_f32() * 1.0;
        let vz = (self.next_f32() * 2.0 - 1.0) * 1.4;
        let bob_phase = self.next_f32() * std::f32::consts::TAU;

        match self.drops.spawn(
            kind,
            center,
            Vec3::new(vx, vy, vz),
            count,
            DROP_DEFAULT_PICKUP_DELAY,
            bob_phase,
            &self.items,
        ) {
            SpawnOutcome::Spawned(snap) => {
                let _ = tx.send(ServerToClient::DropSpawned(snap));
            }
            SpawnOutcome::Merged(update) => {
                let _ = tx.send(ServerToClient::DropsUpdated(vec![update]));
            }
        }
    }

    fn spawn_player_throw(
        &mut self,
        kind: ItemKind,
        count: u8,
        tx: &Sender<ServerToClient>,
    ) {
        if count == 0 {
            return;
        }
        let Some(origin) = self.player_pos else {
            return;
        };
        let forward = self.player_forward.normalize_or_zero();
        let dir = if forward.length_squared() > 1e-4 {
            forward
        } else {
            Vec3::NEG_Z
        };
        let spawn_pos = origin + Vec3::new(0.0, 0.35, 0.0) + dir * 0.45;
        let jitter_x = (self.next_f32() * 2.0 - 1.0) * 0.25;
        let jitter_z = (self.next_f32() * 2.0 - 1.0) * 0.25;
        let vel = dir * 5.2 + Vec3::new(jitter_x, 1.8, jitter_z);
        let bob_phase = self.next_f32() * std::f32::consts::TAU;

        // WHY: Use a longer pickup delay on player-thrown drops so they clear the magnet radius.
        match self.drops.spawn(
            kind.to_drop_kind(),
            spawn_pos,
            vel,
            count as u16,
            DROP_THROW_PICKUP_DELAY,
            bob_phase,
            &self.items,
        ) {
            SpawnOutcome::Spawned(snap) => {
                let _ = tx.send(ServerToClient::DropSpawned(snap));
            }
            SpawnOutcome::Merged(update) => {
                let _ = tx.send(ServerToClient::DropsUpdated(vec![update]));
            }
        }
    }

    fn tick_drops(&mut self, dt: f32, tx: &Sender<ServerToClient>) {
        if self.drops.is_empty() {
            return;
        }
        let mut adapter = InventoryPickupAdapter::new(&mut self.inventory, &self.items);
        let events = self.drops.tick(
            dt,
            &self.world,
            &self.items,
            self.player_pos,
            self.player_game_mode,
            &mut adapter,
        );
        let inv_changed = adapter.changed;
        let inv_deltas = if inv_changed {
            adapter.take_deduped_deltas()
        } else {
            Vec::new()
        };

        if !events.removed.is_empty() {
            let _ = tx.send(ServerToClient::DropsRemoved(events.removed));
        }
        for picked in events.picked_up {
            let _ = tx.send(ServerToClient::DropPickedUp {
                id: picked.id,
                kind: picked.kind,
                count: picked.count,
            });
        }
        if !events.updated.is_empty() {
            let _ = tx.send(ServerToClient::DropsUpdated(events.updated));
        }
        if inv_changed {
            self.send_inventory_delta(inv_deltas, None, tx);
        }
    }

    /// Ticks persistent block containers (e.g. furnaces) at fixed 20 TPS even while closed.
    fn tick_containers(&mut self, tx: &Sender<ServerToClient>) {
        if self.containers.is_empty() {
            return;
        }
        let open_pos = match &self.open_container {
            Some(OpenContainer::Persistent { pos }) => Some(*pos),
            _ => None,
        };
        let mut open_snapshot = None;
        for (&pos, container) in &mut self.containers {
            if container.tick_one(&self.smelting, &self.items) && open_pos == Some(pos) {
                open_snapshot = Some(container.snapshot(pos));
            }
        }
        if let Some(snap) = open_snapshot {
            let _ = tx.send(ServerToClient::ContainerUpdated(snap));
        }
    }

    /// Applies a single `ClientToServer` message; returns `false` on shutdown.
    fn handle_message(&mut self, msg: ClientToServer, tx: &Sender<ServerToClient>) -> bool {
        match msg {
            ClientToServer::UpdatePlayerChunk {
                cx,
                cz,
                render_distance,
            } => {
                self.player_chunk = Some((cx, cz));
                self.render_distance = render_distance.max(1);
                true
            }
            ClientToServer::UpdatePlayerPos { pos, forward } => {
                self.player_pos = Some(Vec3::from_array(pos));
                self.player_forward = Vec3::from_array(forward);
                true
            }
            ClientToServer::SetGameMode { game_mode } => {
                self.handle_set_game_mode(game_mode, tx);
                true
            }
            ClientToServer::SelectHotbarSlot { slot } => {
                self.inventory.select_hotbar(slot);
                true
            }
            ClientToServer::BreakBlock { pos } => {
                self.handle_break_block(pos, tx);
                true
            }
            ClientToServer::PlaceBlock {
                pos,
                player_aabb_min,
                player_aabb_max,
            } => {
                self.handle_place_block(pos, player_aabb_min, player_aabb_max, tx);
                true
            }
            ClientToServer::InteractBlock { pos } => {
                self.handle_interact_block(pos, tx);
                true
            }
            ClientToServer::PickBlock { block_id } => {
                self.handle_pick_block(block_id, tx);
                true
            }
            ClientToServer::InventoryClick { slot, action } => {
                self.handle_inventory_click(slot, action, tx);
                true
            }
            ClientToServer::CraftingClickInput { slot, action } => {
                self.handle_crafting_click_input(slot, action, tx);
                true
            }
            ClientToServer::CraftingClickOutput { action } => {
                self.handle_crafting_click_output(action, tx);
                true
            }
            ClientToServer::ContainerClick { slot, action } => {
                self.handle_container_click(slot, action, tx);
                true
            }
            ClientToServer::ContainerAction { action } => {
                self.handle_container_action(action, tx);
                true
            }
            ClientToServer::DragDistribute { mode, slots } => {
                self.handle_drag_distribute(mode, &slots, tx);
                true
            }
            ClientToServer::InventoryDrop { whole_stack } => {
                self.handle_inventory_drop(whole_stack, tx);
                true
            }
            ClientToServer::InventoryDropCursor { whole_stack } => {
                self.handle_inventory_drop_cursor(whole_stack, tx);
                true
            }
            ClientToServer::InventoryClose => {
                self.handle_inventory_close(tx);
                true
            }
            ClientToServer::CreativeCatalog { action } => {
                self.handle_creative_catalog(action, tx);
                true
            }
            ClientToServer::CreativeClearInventory => {
                self.handle_creative_clear(tx);
                true
            }
            ClientToServer::Shutdown => false,
        }
    }

    fn handle_set_game_mode(&mut self, game_mode: GameMode, tx: &Sender<ServerToClient>) {
        if self.player_game_mode == game_mode {
            return;
        }
        self.player_game_mode = game_mode;
        // Return held cursor, crafting grid, and transient container items when entering Spectator.
        if game_mode == GameMode::Spectator {
            let was_table = matches!(self.crafting_mode, CraftingMode::Table3x3 { .. });
            let was_container = self.open_container.is_some();
            self.handle_inventory_close(tx);
            if was_table {
                let _ = tx.send(ServerToClient::CraftingClosed);
            }
            if was_container {
                let _ = tx.send(ServerToClient::ContainerClosed);
            }
        }
        let _ = tx.send(ServerToClient::GameModeChanged(game_mode));
    }

    fn handle_break_block(&mut self, pos: [i32; 3], tx: &Sender<ServerToClient>) {
        let game_mode = self.player_game_mode;
        if game_mode == GameMode::Spectator {
            return;
        }
        let [wx, wy, wz] = pos;
        let VoxelSample::Loaded(existing) = self.world.sample_block(wx, wy, wz) else {
            return;
        };
        if existing == BLOCK_AIR {
            return;
        }
        if game_mode != GameMode::Creative
            && (existing == BLOCK_BEDROCK || self.registry.get(existing).is_unbreakable())
        {
            return;
        }
        if self.world.set_block(wx, wy, wz, BLOCK_AIR) {
            let _ = tx.send(ServerToClient::BlockChanged {
                pos,
                block_id: BLOCK_AIR,
            });
            self.drops.wake_near_block(wx, wy, wz);

            let center = Vec3::new(wx as f32 + 0.5, wy as f32 + 0.5, wz as f32 + 0.5);

            // Close any open crafting table anchored to the broken block.
            if self.crafting_mode == (CraftingMode::Table3x3 { pos }) {
                self.handle_inventory_close(tx);
                let _ = tx.send(ServerToClient::CraftingClosed);
            }

            // Close any open container anchored to the broken block.
            if self.open_container.as_ref().is_some_and(|c| c.pos() == pos) {
                self.handle_inventory_close(tx);
                let _ = tx.send(ServerToClient::ContainerClosed);
            }

            // Always spill stored persistent container contents so players never silently lose items.
            if let Some(mut container) = self.containers.remove(&pos) {
                let (stacks, stored_xp) = container.drain_all();
                for stack in stacks {
                    self.spawn_drop_pop(stack.kind.to_drop_kind(), center, stack.count as u16, tx);
                }
                if game_mode == GameMode::Survival && stored_xp > 0 {
                    let xp_orb = stored_xp.min(u16::MAX as u32) as u16;
                    self.spawn_drop_pop(DropKind::Xp, center, xp_orb, tx);
                }
            }

            // Spawn block drops & ore XP only in Survival (Creative breaks silently).
            if game_mode == GameMode::Survival {
                let drop = self.drop_table.get(existing);
                if let Some(kind) = drop.kind {
                    if drop.count > 0 {
                        self.spawn_drop_pop(kind, center, drop.count, tx);
                    }
                }
                if drop.xp > 0 {
                    self.spawn_drop_pop(DropKind::Xp, center, drop.xp, tx);
                }
            }
        }
    }

    fn handle_place_block(
        &mut self,
        pos: [i32; 3],
        player_aabb_min: [f32; 3],
        player_aabb_max: [f32; 3],
        tx: &Sender<ServerToClient>,
    ) {
        let game_mode = self.player_game_mode;
        if game_mode == GameMode::Spectator {
            return;
        }

        // WHY: Server derives placed block solely from the authoritative selected hotbar slot.
        let Some(selected) = self.inventory.selected_stack() else {
            return;
        };
        let Some(block_id) = selected.kind.block_id() else {
            return;
        };
        if block_id == BLOCK_AIR || !self.registry.get(block_id).defined {
            return;
        }

        let [wx, wy, wz] = pos;
        let VoxelSample::Loaded(existing) = self.world.sample_block(wx, wy, wz) else {
            return;
        };
        // Allow replacing air or non-solid blocks (e.g. water, sugarcane).
        if existing != BLOCK_AIR && is_block_solid(existing) {
            return;
        }

        // WHY: Prevent placing a solid block inside the player's body until the server
        // tracks authoritative player transforms directly.
        if game_mode.has_collision() && is_block_solid(block_id) {
            let block_aabb = Aabb {
                min: Vec3::new(wx as f32, wy as f32, wz as f32),
                max: Vec3::new((wx + 1) as f32, (wy + 1) as f32, (wz + 1) as f32),
            };
            let player_aabb = Aabb {
                min: Vec3::from_array(player_aabb_min),
                max: Vec3::from_array(player_aabb_max),
            };
            if block_aabb.intersects(&player_aabb) {
                return;
            }
        }

        if self.world.set_block(wx, wy, wz, block_id) {
            let _ = tx.send(ServerToClient::BlockChanged { pos, block_id });
            self.drops.wake_near_block(wx, wy, wz);

            if game_mode == GameMode::Survival {
                if let Some(delta) = self.inventory.consume_selected_block(block_id) {
                    self.send_inventory_delta(vec![delta], None, tx);
                }
            }
        }
    }

    fn handle_pick_block(&mut self, block_id: u8, tx: &Sender<ServerToClient>) {
        let (changed, deltas, selected_changed) = self.inventory.pick_block(
            block_id,
            self.player_game_mode,
            &self.registry,
            &self.items,
        );
        if changed {
            let selected = selected_changed.then_some(self.inventory.selected_hotbar());
            self.send_inventory_delta(deltas, selected, tx);
        }
    }

    fn handle_interact_block(&mut self, pos: [i32; 3], tx: &Sender<ServerToClient>) {
        if self.player_game_mode == GameMode::Spectator {
            return;
        }
        let [wx, wy, wz] = pos;
        if let Some(player_pos) = self.player_pos {
            let center = Vec3::new(wx as f32 + 0.5, wy as f32 + 0.5, wz as f32 + 0.5);
            // WHY: Allow slight slack over 5.0 eye reach since `player_pos` is torso center.
            if player_pos.distance_squared(center) > 7.0 * 7.0 {
                return;
            }
        }
        let VoxelSample::Loaded(block_id) = self.world.sample_block(wx, wy, wz) else {
            return;
        };
        let interact = self.registry.get(block_id).interact;
        match interact {
            BlockInteraction::None => {}
            BlockInteraction::CraftingTable => {
                self.close_open_container_only(tx);
                // Return any stale items from a previous crafting session before opening 3x3.
                self.return_crafting_grid_to_inventory(tx);
                self.crafting_mode = CraftingMode::Table3x3 { pos };
                self.crafting.reset_to_3x3();
                let _ = tx.send(ServerToClient::CraftingOpened(
                    self.crafting.snapshot(self.crafting_mode),
                ));
            }
            _ => {
                if let Some(kind) = ContainerKind::from_interaction(interact) {
                    self.open_block_container(pos, kind, tx);
                }
            }
        }
    }

    fn open_block_container(
        &mut self,
        pos: [i32; 3],
        kind: ContainerKind,
        tx: &Sender<ServerToClient>,
    ) {
        self.return_crafting_grid_to_inventory(tx);
        self.crafting_mode = CraftingMode::Inventory2x2;
        self.crafting.reset_to_2x2();
        self.close_open_container_only(tx);

        let snapshot = if kind.is_persistent() {
            let entry = self
                .containers
                .entry(pos)
                .or_insert_with(|| ContainerData::new(kind));
            if entry.kind != kind {
                *entry = ContainerData::new(kind);
            }
            let snap = entry.snapshot(pos);
            self.open_container = Some(OpenContainer::Persistent { pos });
            snap
        } else {
            let data = ContainerData::new(kind);
            let snap = data.snapshot(pos);
            self.open_container = Some(OpenContainer::Transient { pos, data });
            snap
        };

        let _ = tx.send(ServerToClient::ContainerOpened(snapshot));
    }

    /// Closes any currently open container without touching cursor/crafting state.
    fn close_open_container_only(&mut self, tx: &Sender<ServerToClient>) {
        let Some(open) = self.open_container.take() else {
            return;
        };
        if let OpenContainer::Transient { mut data, .. } = open {
            let (overflow, deltas, _) =
                data.clear_into_inventory(&mut self.inventory, &self.items);
            for (kind, count) in overflow {
                self.spawn_player_throw(kind, count, tx);
            }
            if !deltas.is_empty() {
                self.send_inventory_delta(deltas, None, tx);
            }
        }
    }

    fn handle_inventory_click(
        &mut self,
        slot: u8,
        action: SlotClickAction,
        tx: &Sender<ServerToClient>,
    ) {
        // WHY: When a container is open, Shift+Click on a player slot quick-moves into the
        // container first before falling back to hotbar <-> main inventory swapping.
        if action == SlotClickAction::ShiftLeft && self.open_container.is_some() {
            let mut moved = false;
            let mut snapshot = None;
            let mut inv_changed = false;
            let mut inv_deltas = Vec::new();

            if let Some(open) = self.open_container.as_mut() {
                let pos = open.pos();
                let container = match open {
                    OpenContainer::Persistent { pos } => self.containers.get_mut(pos),
                    OpenContainer::Transient { data, .. } => Some(data),
                };
                if let Some(container) = container {
                    let (did_move, res) = container.quick_insert_from_player(
                        slot,
                        &mut self.inventory,
                        self.player_game_mode,
                        &self.items,
                        &self.smelting,
                    );
                    moved = did_move;
                    inv_changed = res.inventory_changed;
                    inv_deltas = res.inventory_deltas;
                    if res.container_changed {
                        snapshot = Some(container.snapshot(pos));
                    }
                }
            }

            if moved {
                if inv_changed {
                    self.send_inventory_delta(inv_deltas, None, tx);
                }
                if let Some(snap) = snapshot {
                    let _ = tx.send(ServerToClient::ContainerUpdated(snap));
                }
                return;
            }
        }

        let (changed, deltas) =
            self.inventory
                .click_slot(slot, action, self.player_game_mode, &self.items);
        if changed {
            self.send_inventory_delta(deltas, None, tx);
        }
    }

    fn handle_container_click(
        &mut self,
        slot: u8,
        action: SlotClickAction,
        tx: &Sender<ServerToClient>,
    ) {
        let mut snapshot = None;
        let mut inv_changed = false;
        let mut inv_deltas = Vec::new();

        if let Some(open) = self.open_container.as_mut() {
            let pos = open.pos();
            let container = match open {
                OpenContainer::Persistent { pos } => self.containers.get_mut(pos),
                OpenContainer::Transient { data, .. } => Some(data),
            };
            if let Some(container) = container {
                let res = container.click_slot(
                    slot,
                    action,
                    &mut self.inventory,
                    self.player_game_mode,
                    &self.items,
                    &self.smelting,
                );
                inv_changed = res.inventory_changed;
                inv_deltas = res.inventory_deltas;
                if res.container_changed {
                    snapshot = Some(container.snapshot(pos));
                }
            }
        }

        if inv_changed {
            self.send_inventory_delta(inv_deltas, None, tx);
        }
        if let Some(snap) = snapshot {
            let _ = tx.send(ServerToClient::ContainerUpdated(snap));
        }
    }

    fn handle_container_action(&mut self, action: ContainerAction, _tx: &Sender<ServerToClient>) {
        // WIP: Dispatches future non-slot container controls (Villager trade selection, enchanting).
        match action {
            ContainerAction::Noop => {}
        }
    }

    fn handle_crafting_click_input(
        &mut self,
        slot: u8,
        action: SlotClickAction,
        tx: &Sender<ServerToClient>,
    ) {
        let res = self.crafting.click_input_slot(
            slot,
            action,
            &mut self.inventory,
            self.player_game_mode,
            &self.items,
            &self.recipes,
        );
        if res.inventory_changed {
            self.send_inventory_delta(res.inventory_deltas, None, tx);
        }
        if res.crafting_changed {
            let _ = tx.send(ServerToClient::CraftingUpdated(
                self.crafting.snapshot(self.crafting_mode),
            ));
        }
    }

    fn handle_crafting_click_output(
        &mut self,
        action: SlotClickAction,
        tx: &Sender<ServerToClient>,
    ) {
        let res = self.crafting.click_output_slot(
            action,
            &mut self.inventory,
            self.player_game_mode,
            &self.items,
            &self.recipes,
        );
        if res.inventory_changed {
            self.send_inventory_delta(res.inventory_deltas, None, tx);
        }
        if res.crafting_changed {
            let _ = tx.send(ServerToClient::CraftingUpdated(
                self.crafting.snapshot(self.crafting_mode),
            ));
        }
    }

    fn handle_drag_distribute(
        &mut self,
        mode: DragDistributeMode,
        slots: &[ContainerSlot],
        tx: &Sender<ServerToClient>,
    ) {
        if self.open_container.is_some() {
            let mut snapshot = None;
            let mut inv_changed = false;
            let mut inv_deltas = Vec::new();

            if let Some(open) = self.open_container.as_mut() {
                let pos = open.pos();
                let container = match open {
                    OpenContainer::Persistent { pos } => self.containers.get_mut(pos),
                    OpenContainer::Transient { data, .. } => Some(data),
                };
                if let Some(container) = container {
                    let res = container.apply_drag_distribute(
                        mode,
                        slots,
                        &mut self.inventory,
                        self.player_game_mode,
                        &self.items,
                        &self.smelting,
                    );
                    inv_changed = res.inventory_changed;
                    inv_deltas = res.inventory_deltas;
                    if res.container_changed {
                        snapshot = Some(container.snapshot(pos));
                    }
                }
            }

            if inv_changed {
                self.send_inventory_delta(inv_deltas, None, tx);
            }
            if let Some(snap) = snapshot {
                let _ = tx.send(ServerToClient::ContainerUpdated(snap));
            }
            return;
        }

        let res = self.crafting.apply_drag_distribute(
            mode,
            slots,
            &mut self.inventory,
            self.player_game_mode,
            &self.items,
            &self.recipes,
        );
        if res.inventory_changed {
            self.send_inventory_delta(res.inventory_deltas, None, tx);
        }
        if res.crafting_changed {
            let _ = tx.send(ServerToClient::CraftingUpdated(
                self.crafting.snapshot(self.crafting_mode),
            ));
        }
    }

    fn return_crafting_grid_to_inventory(&mut self, tx: &Sender<ServerToClient>) -> bool {
        let (overflow, deltas, grid_changed) = self
            .crafting
            .clear_into_inventory(&mut self.inventory, &self.items);
        for (kind, count) in overflow {
            self.spawn_player_throw(kind, count, tx);
        }
        if !deltas.is_empty() {
            self.send_inventory_delta(deltas, None, tx);
        }
        grid_changed
    }

    fn handle_inventory_drop(&mut self, whole_stack: bool, tx: &Sender<ServerToClient>) {
        if self.player_game_mode == GameMode::Spectator {
            return;
        }
        let slot = self.inventory.selected_hotbar();
        if let Some((kind, count, delta)) = self.inventory.drop_from_slot(slot, whole_stack) {
            self.spawn_player_throw(kind, count, tx);
            self.send_inventory_delta(vec![delta], None, tx);
        }
    }

    fn handle_inventory_drop_cursor(&mut self, whole_stack: bool, tx: &Sender<ServerToClient>) {
        if self.player_game_mode == GameMode::Spectator {
            return;
        }
        if let Some((kind, count)) = self.inventory.drop_cursor(whole_stack) {
            self.spawn_player_throw(kind, count, tx);
            self.send_inventory_delta(Vec::new(), None, tx);
        }
    }

    fn handle_inventory_close(&mut self, tx: &Sender<ServerToClient>) {
        let (cursor_overflow, mut deltas, cursor_changed) =
            self.inventory.return_cursor_to_inventory(&self.items);
        let (grid_overflow, grid_deltas, grid_changed) = self
            .crafting
            .clear_into_inventory(&mut self.inventory, &self.items);
        let was_table = matches!(self.crafting_mode, CraftingMode::Table3x3 { .. });

        self.crafting_mode = CraftingMode::Inventory2x2;
        self.crafting.reset_to_2x2();

        let mut transient_overflow = Vec::new();
        if let Some(open) = self.open_container.take() {
            if let OpenContainer::Transient { mut data, .. } = open {
                let (ovf, cont_deltas, _) =
                    data.clear_into_inventory(&mut self.inventory, &self.items);
                transient_overflow = ovf;
                deltas.extend(cont_deltas);
            }
        }

        if let Some((kind, count)) = cursor_overflow {
            self.spawn_player_throw(kind, count, tx);
        }
        for (kind, count) in grid_overflow {
            self.spawn_player_throw(kind, count, tx);
        }
        for (kind, count) in transient_overflow {
            self.spawn_player_throw(kind, count, tx);
        }

        deltas.extend(grid_deltas);
        if cursor_changed || !deltas.is_empty() {
            let deduped = dedup_slot_deltas(&self.inventory, deltas);
            self.send_inventory_delta(deduped, None, tx);
        }
        if grid_changed || was_table {
            let _ = tx.send(ServerToClient::CraftingUpdated(
                self.crafting.snapshot(self.crafting_mode),
            ));
        }
    }

    fn handle_creative_catalog(
        &mut self,
        action: CreativeCatalogAction,
        tx: &Sender<ServerToClient>,
    ) {
        if self.player_game_mode != GameMode::Creative {
            return;
        }
        let (changed, deltas) =
            self.inventory
                .creative_catalog(action, &self.registry, &self.items);
        if changed {
            self.send_inventory_delta(deltas, None, tx);
        }
    }

    fn handle_creative_clear(&mut self, tx: &Sender<ServerToClient>) {
        if self.player_game_mode != GameMode::Creative {
            return;
        }
        let (changed, deltas) = self.inventory.clear_all();
        if changed {
            self.send_inventory_delta(deltas, None, tx);
        }
    }
}

fn run_server_loop(seed: u32, rx: Receiver<ClientToServer>, tx: Sender<ServerToClient>) {
    let registry = BlockRegistry::load_from_file(BLOCKS_JSON_PATH);
    let items = ItemRegistry::load_from_file(ITEMS_JSON_PATH);
    let recipes = RecipeRegistry::load_from_file(RECIPES_JSON_PATH, &registry, &items);
    let smelting = SmeltingTable::load_from_file(SMELTING_JSON_PATH, &registry, &items);
    let drop_table = DropTable::build(&registry, &items);

    let mut state = ServerState {
        registry,
        items,
        recipes,
        smelting,
        drop_table,
        world: World::new(),
        drops: DropPool::new(),
        // Start with an empty hotbar/inventory now that Creative catalog & crafting exist.
        inventory: PlayerInventory::new(),
        crafting: CraftingGrid::new_2x2(),
        crafting_mode: CraftingMode::Inventory2x2,
        containers: FxHashMap::default(),
        open_container: None,
        player_chunk: None,
        player_pos: None,
        player_forward: Vec3::NEG_Z,
        // Start in Creative to match spawn hover at y=165; client can cycle via SetGameMode.
        player_game_mode: GameMode::Creative,
        render_distance: 16,
        rng_state: (seed as u64) ^ 0xA076_1D64_78BD_642F,
    };

    // Push authoritative initial game mode & inventory snapshot immediately on session start.
    let _ = tx.send(ServerToClient::GameModeChanged(state.player_game_mode));
    let _ = tx.send(ServerToClient::InventorySnapshot(state.inventory.snapshot()));

    let mut loaded_columns: FxHashSet<(i32, i32)> = FxHashSet::default();
    let mut next_tick = Instant::now() + SERVER_TICK_DURATION;

    loop {
        // Block until initial player chunk arrives
        if state.player_chunk.is_none() {
            match rx.recv() {
                Ok(msg) => {
                    if !state.handle_message(msg, &tx) {
                        break;
                    }
                }
                Err(_) => break,
            }
            next_tick = Instant::now() + SERVER_TICK_DURATION;
        }

        // Drain any newer client updates before ticking or generating chunks
        let mut should_exit = false;
        loop {
            match rx.try_recv() {
                Ok(msg) => {
                    if !state.handle_message(msg, &tx) {
                        should_exit = true;
                        break;
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    should_exit = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if should_exit {
            break;
        }

        // Fixed 20 TPS entity & block-entity simulation (capped to prevent spiral-of-death after heavy worldgen)
        let now = Instant::now();
        let mut catchup = 0;
        while now >= next_tick && catchup < MAX_CATCHUP_TICKS {
            state.tick_drops(SERVER_TICK_DT, &tx);
            state.tick_containers(&tx);
            next_tick += SERVER_TICK_DURATION;
            catchup += 1;
        }
        if catchup == MAX_CATCHUP_TICKS && now >= next_tick {
            next_tick = now + SERVER_TICK_DURATION;
        }

        let Some((cam_cx, cam_cz)) = state.player_chunk else {
            continue;
        };
        let render_distance = state.render_distance;

        // 1. Unload columns beyond render_distance + hysteresis
        let unload_limit = render_distance + UNLOAD_HYSTERESIS;
        let to_unload: Vec<(i32, i32)> = loaded_columns
            .iter()
            .copied()
            .filter(|&(cx, cz)| {
                (cx - cam_cx).abs() > unload_limit || (cz - cam_cz).abs() > unload_limit
            })
            .collect();

        let mut unloaded_drop_ids = Vec::new();
        for (cx, cz) in to_unload {
            loaded_columns.remove(&(cx, cz));
            for cy in 0..WORLD_HEIGHT_CHUNKS {
                let pos = ChunkPos { x: cx, y: cy, z: cz };
                state.world.unload_chunk(pos);
                unloaded_drop_ids.extend(state.drops.unload_chunk(pos));
                if tx.send(ServerToClient::ChunkUnloaded(pos)).is_err() {
                    return;
                }
            }
        }
        if !unloaded_drop_ids.is_empty()
            && tx
                .send(ServerToClient::DropsRemoved(unloaded_drop_ids))
                .is_err()
        {
            return;
        }

        // 2. Gather missing columns within render_distance, sorted closest-first
        let mut missing = Vec::new();
        for dz in -render_distance..=render_distance {
            for dx in -render_distance..=render_distance {
                let col = (cam_cx + dx, cam_cz + dz);
                if !loaded_columns.contains(&col) {
                    missing.push((col, dx * dx + dz * dz));
                }
            }
        }

        if missing.is_empty() {
            // Sleep until the next 20 TPS tick or an incoming client message
            let wait = next_tick
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(16));
            match rx.recv_timeout(wait) {
                Ok(msg) => {
                    if !state.handle_message(msg, &tx) {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            continue;
        }

        missing.sort_unstable_by_key(|&(_, dist_sq)| dist_sq);
        let batch: Vec<(i32, i32)> = missing
            .into_iter()
            .take(MAX_COLUMNS_PER_TICK)
            .map(|(col, _)| col)
            .collect();

        for &col in &batch {
            loaded_columns.insert(col);
        }

        // 3. Generate the batch in parallel via worldgen (Rayon)
        let generated = worldgen::generate_columns_parallel(&batch, seed);
        for ((cx, cz), chunks) in generated {
            for (pos, maybe_chunk) in chunks {
                if let Some(chunk) = maybe_chunk {
                    state.world.insert_chunk(chunk);
                    if tx
                        .send(ServerToClient::ChunkLoaded(Box::new(chunk)))
                        .is_err()
                    {
                        return;
                    }
                } else {
                    state.world.mark_air_chunk(pos);
                }
            }
            state.world.mark_column_loaded(cx, cz);
            if tx.send(ServerToClient::ColumnLoaded { cx, cz }).is_err() {
                return;
            }
        }
    }
}
