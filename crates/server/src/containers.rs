use glam::Vec3;
use std::sync::mpsc::Sender;
use world::{
    BlockInteraction, ContainerAction, ContainerData, ContainerKind, ContainerSlot, CraftingMode,
    CreativeCatalogAction, DragDistributeMode, GameMode, SlotClickAction, VoxelSample,
    dedup_slot_deltas,
};

use super::{ServerState, ServerToClient};

pub(super) enum OpenContainer {
    /// Backed by `ServerState::containers[&pos]` (Chest, Furnace, BrewingStand).
    Persistent { pos: [i32; 3] },
    /// Ephemeral session container (EnchantingTable, Anvil); returns items on close.
    Transient { pos: [i32; 3], data: ContainerData },
}

impl OpenContainer {
    #[inline]
    pub(super) fn pos(&self) -> [i32; 3] {
        match *self {
            Self::Persistent { pos } | Self::Transient { pos, .. } => pos,
        }
    }
}

impl ServerState {
    /// Ticks persistent block containers (e.g. furnaces) at fixed 20 TPS even while closed.
    pub(super) fn tick_containers(&mut self, tx: &Sender<ServerToClient>) {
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

    pub(super) fn handle_interact_block(&mut self, pos: [i32; 3], tx: &Sender<ServerToClient>) {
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

    pub(super) fn handle_inventory_click(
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

    pub(super) fn handle_container_click(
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

    pub(super) fn handle_container_action(
        &mut self,
        action: ContainerAction,
        _tx: &Sender<ServerToClient>,
    ) {
        // WIP: Dispatches future non-slot container controls (Villager trade selection, enchanting).
        match action {
            ContainerAction::Noop => {}
        }
    }

    pub(super) fn handle_crafting_click_input(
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

    pub(super) fn handle_crafting_click_output(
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

    pub(super) fn handle_drag_distribute(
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

    pub(super) fn handle_inventory_drop(&mut self, whole_stack: bool, tx: &Sender<ServerToClient>) {
        if self.player_game_mode == GameMode::Spectator {
            return;
        }
        let slot = self.inventory.selected_hotbar();
        if let Some((kind, count, delta)) = self.inventory.drop_from_slot(slot, whole_stack) {
            self.spawn_player_throw(kind, count, tx);
            self.send_inventory_delta(vec![delta], None, tx);
        }
    }

    pub(super) fn handle_inventory_drop_cursor(
        &mut self,
        whole_stack: bool,
        tx: &Sender<ServerToClient>,
    ) {
        if self.player_game_mode == GameMode::Spectator {
            return;
        }
        if let Some((kind, count)) = self.inventory.drop_cursor(whole_stack) {
            self.spawn_player_throw(kind, count, tx);
            self.send_inventory_delta(Vec::new(), None, tx);
        }
    }

    pub(super) fn handle_inventory_close(&mut self, tx: &Sender<ServerToClient>) {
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

    pub(super) fn handle_creative_catalog(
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

    pub(super) fn handle_creative_clear(&mut self, tx: &Sender<ServerToClient>) {
        if self.player_game_mode != GameMode::Creative {
            return;
        }
        let (changed, deltas) = self.inventory.clear_all();
        if changed {
            self.send_inventory_delta(deltas, None, tx);
        }
    }
}

