mod containers;
mod protocol;

// KEEP: Re-export protocol enums so server::{ClientToServer, ServerToClient} callers stay intact.
pub use protocol::*;

use containers::OpenContainer;
use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use world::{
    Aabb, BLOCK_AIR, BLOCK_BEDROCK, BlockRegistry, ChunkPos, ContainerData, CraftingGrid,
    CraftingMode, DROP_DEFAULT_PICKUP_DELAY, DROP_THROW_PICKUP_DELAY, DropKind, DropPool,
    DropTable, GameMode, HitMobOutcome, InventoryPickupAdapter, ItemKind, ItemRegistry, MobKind,
    MobPool, PlayerInventory, RECIPES_DIR_PATH, RecipeRegistry, SlotDelta, SmeltingTable,
    SpawnOutcome, VoxelSample, WORLD_HEIGHT_CHUNKS, World, WorldColdPools, can_harvest_block,
    compute_break_ticks, is_block_solid,
};

const MAX_COLUMNS_PER_TICK: usize = 16;
const UNLOAD_HYSTERESIS: i32 = 2;
const SERVER_TICK_DT: f32 = 0.05; // 20 TPS fixed simulation timestep
const SERVER_TICK_DURATION: Duration = Duration::from_millis(50);
const MAX_CATCHUP_TICKS: usize = 4;
// WHY: Match client reach with a small tolerance for network/tick drift.
const MAX_MINING_REACH: f32 = 6.0;
// WHY: Allow slight tick slack between client prediction and server 20 TPS clock.
const MINING_TICK_TOLERANCE: u64 = 2;
const MAX_PLAYER_HEALTH: u8 = 20;

#[derive(Clone, Copy, Debug)]
struct ActiveMining {
    target_pos: [i32; 3],
    start_tick: u64,
    hotbar_slot: u8,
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

struct ServerState {
    registry: BlockRegistry,
    items: ItemRegistry,
    recipes: RecipeRegistry,
    smelting: SmeltingTable,
    drop_table: DropTable,
    world: World,
    cold_pools: WorldColdPools,
    drops: DropPool,
    mobs: MobPool,
    pigs_spawned: bool,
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
    player_health: u8,
    render_distance: i32,
    tick_count: u64,
    active_mining: Option<ActiveMining>,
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

    fn spawn_player_throw(&mut self, kind: ItemKind, count: u8, tx: &Sender<ServerToClient>) {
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

    fn find_surface_y(&self, wx: i32, wz: i32) -> Option<i32> {
        let top = WORLD_HEIGHT_CHUNKS * 16 - 1;
        for wy in (1..=top).rev() {
            let VoxelSample::Loaded(id) = self.world.sample_block(wx, wy, wz) else {
                return None;
            };
            if is_block_solid(id) {
                return Some(wy + 1);
            }
        }
        None
    }

    fn try_spawn_initial_pigs(&mut self, tx: &Sender<ServerToClient>) {
        if self.pigs_spawned {
            return;
        }
        let Some(player_pos) = self.player_pos else {
            return;
        };
        let px = player_pos.x.floor() as i32;
        let pz = player_pos.z.floor() as i32;

        // WHY: Spawn a small starter herd once the terrain near the player is loaded.
        let mut spawned = 0;
        for _ in 0..24 {
            if spawned >= 6 {
                break;
            }
            let ox = ((self.next_f32() * 2.0 - 1.0) * 18.0) as i32;
            let oz = ((self.next_f32() * 2.0 - 1.0) * 18.0) as i32;
            let wx = px + ox;
            let wz = pz + oz;
            if let Some(wy) = self.find_surface_y(wx, wz) {
                let snap = self
                    .mobs
                    .spawn_pig(Vec3::new(wx as f32 + 0.5, wy as f32, wz as f32 + 0.5));
                let _ = tx.send(ServerToClient::MobSpawned(snap));
                spawned += 1;
            }
        }
        if spawned > 0 {
            self.pigs_spawned = true;
        }
    }

    fn tick_mobs(&mut self, dt: f32, tx: &Sender<ServerToClient>) {
        self.try_spawn_initial_pigs(tx);
        if self.mobs.is_empty() {
            return;
        }
        let updates = self.mobs.tick(dt, &self.world);
        if !updates.is_empty() {
            let _ = tx.send(ServerToClient::MobsUpdated(updates));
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
                if self.inventory.select_hotbar(slot) {
                    // WHY: Switching the active hotbar tool resets any in-progress mining timer.
                    self.active_mining = None;
                }
                true
            }
            ClientToServer::TakeDamage { amount } => {
                self.handle_take_damage(amount, tx);
                true
            }
            ClientToServer::AttackMob { id } => {
                self.handle_attack_mob(id, tx);
                true
            }
            ClientToServer::StartMining { pos } => {
                self.handle_start_mining(pos);
                true
            }
            ClientToServer::CancelMining => {
                self.active_mining = None;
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

    fn handle_take_damage(&mut self, amount: u8, tx: &Sender<ServerToClient>) {
        if self.player_game_mode != GameMode::Survival || amount == 0 {
            return;
        }
        self.player_health = self.player_health.saturating_sub(amount);
        if self.player_health == 0 {
            // WHY: On death, clear the player's inventory and restore full health immediately.
            let (changed, deltas) = self.inventory.clear_all();
            if changed {
                self.send_inventory_delta(deltas, None, tx);
            }
            self.player_health = MAX_PLAYER_HEALTH;
        }
        let _ = tx.send(ServerToClient::PlayerHealthChanged {
            health: self.player_health,
        });
    }

    fn handle_attack_mob(&mut self, id: u64, tx: &Sender<ServerToClient>) {
        if self.player_game_mode == GameMode::Spectator {
            return;
        }
        let Some(target) = self.mobs.entities().iter().find(|e| e.id == id) else {
            return;
        };
        let target_center = target.body.pos + Vec3::new(0.0, target.body.height * 0.5, 0.0);
        if let Some(player_pos) = self.player_pos
            && player_pos.distance_squared(target_center)
                > (MAX_MINING_REACH + 1.0) * (MAX_MINING_REACH + 1.0)
        {
            return;
        }

        // Compute simple melee damage from the held tool/sword.
        let damage = match self
            .inventory
            .selected_stack()
            .and_then(|s| s.kind.item_id())
            .and_then(|item_id| self.items.get(item_id))
        {
            Some(def) => match def.tool_type {
                Some(world::ToolKind::Sword) => 3 + def.harvest_tier.max(1),
                Some(_) => 1 + def.harvest_tier,
                None => 1,
            },
            None => 1,
        };

        let mut kb = self.player_pos.map_or(self.player_forward, |p| {
            Vec3::new(target_center.x - p.x, 0.0, target_center.z - p.z)
        });
        kb.y = 0.0;
        let kb_dir = kb.normalize_or_zero();
        let knockback = kb_dir * 4.5 + Vec3::new(0.0, 4.2, 0.0);

        match self.mobs.damage_mob(id, damage, knockback) {
            Some(HitMobOutcome::Damaged(upd)) => {
                let _ = tx.send(ServerToClient::MobsUpdated(vec![upd]));
            }
            Some(HitMobOutcome::Killed { id, kind, pos }) => {
                let _ = tx.send(ServerToClient::MobsRemoved(vec![id]));
                let center = pos + Vec3::new(0.0, 0.5, 0.0);
                if kind == MobKind::Pig {
                    if let Some(pork_id) = self.items.id_by_name("raw_porkchop") {
                        let count = (1 + (self.next_f32() * 3.0) as u16).min(3);
                        self.spawn_drop_pop(DropKind::Item(pork_id), center, count, tx);
                    }
                    self.spawn_drop_pop(DropKind::Xp, center, 2, tx);
                }
            }
            None => {}
        }
    }

    fn is_within_reach(&self, pos: [i32; 3]) -> bool {
        let Some(player_pos) = self.player_pos else {
            return true;
        };
        let center = Vec3::new(pos[0] as f32 + 0.5, pos[1] as f32 + 0.5, pos[2] as f32 + 0.5);
        player_pos.distance_squared(center) <= MAX_MINING_REACH * MAX_MINING_REACH
    }

    fn handle_start_mining(&mut self, pos: [i32; 3]) {
        if self.player_game_mode != GameMode::Survival {
            self.active_mining = None;
            return;
        }
        if !self.is_within_reach(pos) {
            self.active_mining = None;
            return;
        }
        let VoxelSample::Loaded(existing) = self.world.sample_block(pos[0], pos[1], pos[2]) else {
            self.active_mining = None;
            return;
        };
        if existing == BLOCK_AIR || self.registry.get(existing).is_unbreakable() {
            self.active_mining = None;
            return;
        }
        let hotbar_slot = self.inventory.selected_hotbar();
        if self.active_mining.is_some_and(|m| {
            m.target_pos == pos && m.hotbar_slot == hotbar_slot
        }) {
            return;
        }
        self.active_mining = Some(ActiveMining {
            target_pos: pos,
            start_tick: self.tick_count,
            hotbar_slot,
        });
    }

    fn handle_break_block(&mut self, pos: [i32; 3], tx: &Sender<ServerToClient>) {
        let game_mode = self.player_game_mode;
        if game_mode == GameMode::Spectator {
            return;
        }
        if !self.is_within_reach(pos) {
            return;
        }
        let [wx, wy, wz] = pos;
        let VoxelSample::Loaded(existing) = self.world.sample_block(wx, wy, wz) else {
            return;
        };
        if existing == BLOCK_AIR {
            return;
        }
        let block_def = *self.registry.get(existing);
        if game_mode != GameMode::Creative
            && (existing == BLOCK_BEDROCK || block_def.is_unbreakable())
        {
            return;
        }

        let held_stack = self.inventory.selected_stack();
        let held_kind = held_stack.map(|s| s.kind);
        let required_ticks = if game_mode == GameMode::Survival {
            let Some(req) = compute_break_ticks(&block_def, held_kind, &self.items) else {
                return;
            };
            if req > 0 {
                let hotbar_slot = self.inventory.selected_hotbar();
                let Some(active) = self.active_mining else {
                    return;
                };
                if active.target_pos != pos || active.hotbar_slot != hotbar_slot {
                    return;
                }
                let elapsed = self.tick_count.saturating_sub(active.start_tick);
                if elapsed.saturating_add(MINING_TICK_TOLERANCE) < req as u64 {
                    return;
                }
            }
            req
        } else {
            0
        };

        if self.active_mining.is_some_and(|m| m.target_pos == pos) {
            self.active_mining = None;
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

            // Spawn block drops, ore XP, and apply tool wear only in Survival (Creative breaks silently).
            if game_mode == GameMode::Survival {
                if can_harvest_block(&block_def, held_kind, &self.items) {
                    let drop = self.drop_table.get(existing);
                    if let Some(kind) = drop.kind
                        && drop.count > 0
                    {
                        self.spawn_drop_pop(kind, center, drop.count, tx);
                    }
                    if drop.xp > 0 {
                        self.spawn_drop_pop(DropKind::Xp, center, drop.xp, tx);
                    }
                }

                // Decrement durability on non-instant blocks broken with a durable tool.
                if required_ticks > 0
                    && let Some(stack) = held_stack
                    && stack.kind.max_durability(&self.items) > 0
                {
                    let wear = match (
                        block_def.preferred_tool,
                        stack.kind.item_id().and_then(|id| self.items.get(id)),
                    ) {
                        (Some(pref), Some(item_def)) if item_def.tool_type != Some(pref) => 2,
                        _ => 1,
                    };
                    let next = stack.apply_wear(&mut self.cold_pools, wear, &self.items);
                    let slot_idx = self.inventory.selected_hotbar() as usize;
                    if let Some(delta) = self.inventory.set_slot(slot_idx, next) {
                        self.send_inventory_delta(vec![delta], None, tx);
                    }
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

            if game_mode == GameMode::Survival
                && let Some(delta) = self.inventory.consume_selected_block(block_id)
            {
                self.send_inventory_delta(vec![delta], None, tx);
            }
        }
    }

    fn handle_pick_block(&mut self, block_id: u8, tx: &Sender<ServerToClient>) {
        let (changed, deltas, selected_changed) =
            self.inventory
                .pick_block(block_id, self.player_game_mode, &self.registry, &self.items);
        if changed {
            let selected = selected_changed.then_some(self.inventory.selected_hotbar());
            self.send_inventory_delta(deltas, selected, tx);
        }
    }
}

fn run_server_loop(seed: u32, rx: Receiver<ClientToServer>, tx: Sender<ServerToClient>) {
    let registry = BlockRegistry::new();
    let items = ItemRegistry::new();
    let recipes = RecipeRegistry::load_from_dir(RECIPES_DIR_PATH, &registry, &items);
    // WIP: `SmeltingTable::new()` loads recipes from `.rodata` `SMELTING_ROM`; fuels remain
    // empty until fuel burn times are emitted into ROM codegen.
    let smelting = SmeltingTable::new();
    let drop_table = DropTable::build(&registry, &items);

    let mut state = ServerState {
        registry,
        items,
        recipes,
        smelting,
        drop_table,
        world: World::new(),
        cold_pools: WorldColdPools::new(),
        drops: DropPool::new(),
        mobs: MobPool::new((seed as u64) ^ 0x5049_4753_0000_0001),
        pigs_spawned: false,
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
        player_health: MAX_PLAYER_HEALTH,
        render_distance: 16,
        tick_count: 0,
        active_mining: None,
        rng_state: (seed as u64) ^ 0xA076_1D64_78BD_642F,
    };

    // Push authoritative initial game mode, health & inventory snapshot immediately on session start.
    let _ = tx.send(ServerToClient::GameModeChanged(state.player_game_mode));
    let _ = tx.send(ServerToClient::PlayerHealthChanged {
        health: state.player_health,
    });
    let _ = tx.send(ServerToClient::InventorySnapshot(
        state.inventory.snapshot(),
    ));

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
            state.tick_count = state.tick_count.wrapping_add(1);
            state.tick_drops(SERVER_TICK_DT, &tx);
            state.tick_mobs(SERVER_TICK_DT, &tx);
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
        let mut unloaded_mob_ids = Vec::new();
        for (cx, cz) in to_unload {
            loaded_columns.remove(&(cx, cz));
            for cy in 0..WORLD_HEIGHT_CHUNKS {
                let pos = ChunkPos {
                    x: cx,
                    y: cy,
                    z: cz,
                };
                state.world.unload_chunk(pos);
                unloaded_drop_ids.extend(state.drops.unload_chunk(pos));
                unloaded_mob_ids.extend(state.mobs.unload_chunk(pos));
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
        if !unloaded_mob_ids.is_empty()
            && tx
                .send(ServerToClient::MobsRemoved(unloaded_mob_ids))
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
