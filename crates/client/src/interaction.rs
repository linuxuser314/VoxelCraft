use glam::Vec3;
use winit::event::MouseButton;
use world::{
    BLOCK_AIR, BlockInteraction, BlockRegistry, GameMode, ItemRegistry, SlotStack, VoxelSample,
    World, compute_break_ticks, is_block_fluid,
};

pub const REACH_DISTANCE: f32 = 5.0;
const CREATIVE_BREAK_COOLDOWN: f32 = 0.20;
const SURVIVAL_POST_BREAK_COOLDOWN: f32 = 0.15;
const PLACE_REPEAT_COOLDOWN: f32 = 0.20;

/// Result of a 3D DDA voxel raycast from the player's eye position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaycastHit {
    pub pos: [i32; 3],
    /// Outward face normal of the hit voxel (`[0, 0, 0]` if ray starts inside the block).
    pub normal: [i32; 3],
    pub place_pos: [i32; 3],
    pub block_id: u8,
    pub distance: f32,
}

/// High-level actions emitted by `BlockInteractor` for `App` to dispatch to `server` / `ui`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteractionAction {
    StartMining { pos: [i32; 3] },
    CancelMining,
    BreakBlock { pos: [i32; 3] },
    PlaceBlock { pos: [i32; 3] },
    InteractBlock { pos: [i32; 3] },
    PickBlock { block_id: u8 },
}

/// Amanatides & Woo 3D voxel DDA raycast against loaded non-air, non-fluid blocks.
pub fn raycast_voxel(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RaycastHit> {
    let dir = dir.normalize_or_zero();
    if dir.length_squared() < 1e-6 || max_dist <= 0.0 {
        return None;
    }

    let mut x = origin.x.floor() as i32;
    let mut y = origin.y.floor() as i32;
    let mut z = origin.z.floor() as i32;

    // Allow breaking a targetable block the eye is already inside (e.g. sugarcane/leaves).
    match world.sample_block(x, y, z) {
        VoxelSample::Loaded(id) if id != BLOCK_AIR && !is_block_fluid(id) => {
            return Some(RaycastHit {
                pos: [x, y, z],
                normal: [0, 0, 0],
                place_pos: [x, y, z],
                block_id: id,
                distance: 0.0,
            });
        }
        VoxelSample::Unloaded => return None,
        _ => {}
    }

    let (step_x, mut t_max_x, t_delta_x) = dda_axis(origin.x, dir.x, x);
    let (step_y, mut t_max_y, t_delta_y) = dda_axis(origin.y, dir.y, y);
    let (step_z, mut t_max_z, t_delta_z) = dda_axis(origin.z, dir.z, z);

    loop {
        let (t, normal) = if t_max_x <= t_max_y && t_max_x <= t_max_z {
            let t = t_max_x;
            if t > max_dist {
                return None;
            }
            x += step_x;
            t_max_x += t_delta_x;
            (t, [-step_x, 0, 0])
        } else if t_max_y <= t_max_z {
            let t = t_max_y;
            if t > max_dist {
                return None;
            }
            y += step_y;
            t_max_y += t_delta_y;
            (t, [0, -step_y, 0])
        } else {
            let t = t_max_z;
            if t > max_dist {
                return None;
            }
            z += step_z;
            t_max_z += t_delta_z;
            (t, [0, 0, -step_z])
        };

        match world.sample_block(x, y, z) {
            VoxelSample::Loaded(id) if id != BLOCK_AIR && !is_block_fluid(id) => {
                return Some(RaycastHit {
                    pos: [x, y, z],
                    normal,
                    place_pos: [x + normal[0], y + normal[1], z + normal[2]],
                    block_id: id,
                    distance: t,
                });
            }
            VoxelSample::Unloaded => return None,
            _ => {}
        }
    }
}

#[inline]
fn dda_axis(origin: f32, dir: f32, voxel: i32) -> (i32, f32, f32) {
    if dir > 0.0 {
        let step = 1;
        let t_delta = 1.0 / dir;
        let t_max = ((voxel as f32 + 1.0) - origin) * t_delta;
        (step, t_max, t_delta)
    } else if dir < 0.0 {
        let step = -1;
        let t_delta = -1.0 / dir;
        let t_max = (origin - voxel as f32) * t_delta;
        (step, t_max, t_delta)
    } else {
        (0, f32::INFINITY, f32::INFINITY)
    }
}

/// Manages left-click hold-to-mine, right-click block placement, and middle-click pick.
pub struct BlockInteractor {
    left_held: bool,
    right_held: bool,
    left_just_pressed: bool,
    right_just_pressed: bool,
    middle_just_pressed: bool,
    mining_pos: Option<[i32; 3]>,
    mining_hotbar_slot: Option<u8>,
    mining_elapsed: f32,
    mining_progress: f32,
    pending_cancel_mining: bool,
    break_cooldown: f32,
    place_cooldown: f32,
    current_target: Option<RaycastHit>,
}

impl BlockInteractor {
    pub fn new() -> Self {
        Self {
            left_held: false,
            right_held: false,
            left_just_pressed: false,
            right_just_pressed: false,
            middle_just_pressed: false,
            mining_pos: None,
            mining_hotbar_slot: None,
            mining_elapsed: 0.0,
            mining_progress: 0.0,
            pending_cancel_mining: false,
            break_cooldown: 0.0,
            place_cooldown: 0.0,
            current_target: None,
        }
    }

    pub fn set_mouse_button(&mut self, button: MouseButton, pressed: bool) {
        match button {
            MouseButton::Left => {
                if pressed && !self.left_held {
                    self.left_just_pressed = true;
                }
                self.left_held = pressed;
                if !pressed {
                    self.reset_mining();
                }
            }
            MouseButton::Right => {
                if pressed && !self.right_held {
                    self.right_just_pressed = true;
                }
                self.right_held = pressed;
                if !pressed {
                    self.place_cooldown = 0.0;
                }
            }
            MouseButton::Middle if pressed => {
                self.middle_just_pressed = true;
            }
            _ => {}
        }
    }

    pub fn clear_inputs(&mut self) {
        self.left_held = false;
        self.right_held = false;
        self.left_just_pressed = false;
        self.right_just_pressed = false;
        self.middle_just_pressed = false;
        self.place_cooldown = 0.0;
        self.reset_mining();
    }

    pub fn target(&self) -> Option<RaycastHit> {
        self.current_target
    }

    pub fn mining_progress(&self) -> f32 {
        self.mining_progress
    }

    fn reset_mining(&mut self) {
        if self.mining_pos.take().is_some() {
            self.pending_cancel_mining = true;
        }
        self.mining_hotbar_slot = None;
        self.mining_elapsed = 0.0;
        self.mining_progress = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        eye_pos: Vec3,
        forward: Vec3,
        world: &World,
        registry: &BlockRegistry,
        items: &ItemRegistry,
        game_mode: GameMode,
        active_hotbar_slot: u8,
        active_stack: Option<SlotStack>,
        active_block_id: u8,
        sneaking: bool,
    ) -> Vec<InteractionAction> {
        self.break_cooldown = (self.break_cooldown - dt).max(0.0);
        self.place_cooldown = (self.place_cooldown - dt).max(0.0);

        let left_pressed = std::mem::take(&mut self.left_just_pressed);
        let right_pressed = std::mem::take(&mut self.right_just_pressed);
        let middle_pressed = std::mem::take(&mut self.middle_just_pressed);
        let mut actions = Vec::new();

        if std::mem::take(&mut self.pending_cancel_mining) {
            actions.push(InteractionAction::CancelMining);
        }

        if game_mode == GameMode::Spectator {
            self.current_target = None;
            if self.mining_pos.is_some() {
                self.reset_mining();
                self.pending_cancel_mining = false;
                actions.push(InteractionAction::CancelMining);
            }
            return actions;
        }

        self.current_target = raycast_voxel(world, eye_pos, forward, REACH_DISTANCE);

        // 1. Middle-click pick into active hotbar slot
        if middle_pressed && let Some(hit) = self.current_target {
            actions.push(InteractionAction::PickBlock {
                block_id: hit.block_id,
            });
        }

        // 2. Left-click break / hold-to-mine
        let want_break = self.left_held || left_pressed;
        if want_break {
            if let Some(hit) = self.current_target {
                if game_mode == GameMode::Creative {
                    if self.mining_pos.is_some() {
                        self.reset_mining();
                        self.pending_cancel_mining = false;
                        actions.push(InteractionAction::CancelMining);
                    }
                    if left_pressed || self.break_cooldown <= 0.0 {
                        actions.push(InteractionAction::BreakBlock { pos: hit.pos });
                        self.break_cooldown = CREATIVE_BREAK_COOLDOWN;
                    }
                } else {
                    let held_kind = active_stack.map(|s| s.kind);
                    match compute_break_ticks(registry.get(hit.block_id), held_kind, items) {
                        None => {
                            if self.mining_pos.is_some() {
                                self.reset_mining();
                                self.pending_cancel_mining = false;
                                actions.push(InteractionAction::CancelMining);
                            }
                        }
                        Some(0) => {
                            if self.mining_pos.is_some() {
                                self.reset_mining();
                                self.pending_cancel_mining = false;
                                actions.push(InteractionAction::CancelMining);
                            }
                            if left_pressed || self.break_cooldown <= 0.0 {
                                actions.push(InteractionAction::BreakBlock { pos: hit.pos });
                                self.break_cooldown = CREATIVE_BREAK_COOLDOWN;
                            }
                        }
                        Some(req_ticks) => {
                            let dur = req_ticks as f32 * 0.05;
                            let target_changed = self.mining_pos != Some(hit.pos)
                                || self.mining_hotbar_slot != Some(active_hotbar_slot);
                            if target_changed {
                                self.mining_pos = Some(hit.pos);
                                self.mining_hotbar_slot = Some(active_hotbar_slot);
                                self.mining_elapsed = 0.0;
                                self.mining_progress = 0.0;
                                actions.push(InteractionAction::StartMining { pos: hit.pos });
                            }
                            if self.break_cooldown <= 0.0 {
                                self.mining_elapsed += dt;
                                self.mining_progress = (self.mining_elapsed / dur).clamp(0.0, 1.0);
                                if self.mining_elapsed >= dur {
                                    actions.push(InteractionAction::BreakBlock { pos: hit.pos });
                                    self.mining_pos = None;
                                    self.mining_hotbar_slot = None;
                                    self.mining_elapsed = 0.0;
                                    self.mining_progress = 0.0;
                                    self.break_cooldown = SURVIVAL_POST_BREAK_COOLDOWN;
                                }
                            }
                        }
                    }
                }
            } else if self.mining_pos.is_some() {
                self.reset_mining();
                self.pending_cancel_mining = false;
                actions.push(InteractionAction::CancelMining);
            }
        } else if self.mining_pos.is_some() {
            self.reset_mining();
            self.pending_cancel_mining = false;
            actions.push(InteractionAction::CancelMining);
        }

        // 3. Right-click: interact with interactable blocks (unless sneaking), else place block.
        let want_right = self.right_held || right_pressed;
        if want_right && let Some(hit) = self.current_target {
            let interactable = registry.get(hit.block_id).interact != BlockInteraction::None;
            if interactable && !sneaking {
                // WHY: Only fire on initial press so holding RMB doesn't spam open requests.
                if right_pressed {
                    actions.push(InteractionAction::InteractBlock { pos: hit.pos });
                    self.place_cooldown = PLACE_REPEAT_COOLDOWN;
                }
            } else if active_block_id != BLOCK_AIR
                && hit.normal != [0, 0, 0]
                && (right_pressed || self.place_cooldown <= 0.0)
            {
                actions.push(InteractionAction::PlaceBlock { pos: hit.place_pos });
                self.place_cooldown = PLACE_REPEAT_COOLDOWN;
            }
        }

        actions
    }
}
