use crate::{ItemRegistry, SlotStack};

use super::{ContainerMeta, SmeltingTable};

// KEEP: Re-exported from `assetgen::smelting` so `world::container::FURNACE_SMELT_TICKS`
// and `world::FURNACE_SMELT_TICKS` remain intact from the single `.rodata` definition.
pub use assetgen::smelting::FURNACE_SMELT_TICKS;

/// Furnace slot indices.
pub const FURNACE_SLOT_INPUT: usize = 0;
pub const FURNACE_SLOT_FUEL: usize = 1;
pub const FURNACE_SLOT_OUTPUT: usize = 2;

/// Server-side burn, smelt progress, and accumulated XP state for a `ContainerKind::Furnace`.
#[derive(Clone, Debug)]
pub(super) struct FurnaceState {
    burn_remaining: u16,
    burn_total: u16,
    smelt_progress: u16,
    smelt_total: u16,
    stored_xp: u32,
}

impl Default for FurnaceState {
    fn default() -> Self {
        Self::new()
    }
}

impl FurnaceState {
    pub(super) fn new() -> Self {
        Self {
            burn_remaining: 0,
            burn_total: 0,
            smelt_progress: 0,
            smelt_total: FURNACE_SMELT_TICKS,
            stored_xp: 0,
        }
    }

    #[inline]
    pub(super) fn stored_xp(&self) -> u32 {
        self.stored_xp
    }

    #[inline]
    pub(super) fn take_xp(&mut self) -> u32 {
        std::mem::take(&mut self.stored_xp)
    }

    #[inline]
    pub(super) fn reset_smelt_progress(&mut self) {
        self.smelt_progress = 0;
    }

    pub(super) fn reset_all(&mut self) -> u32 {
        let xp = std::mem::take(&mut self.stored_xp);
        self.burn_remaining = 0;
        self.burn_total = 0;
        self.smelt_progress = 0;
        xp
    }

    pub(super) fn meta(&self) -> ContainerMeta {
        ContainerMeta::Furnace {
            burn_remaining: self.burn_remaining,
            burn_total: self.burn_total,
            smelt_progress: self.smelt_progress,
            smelt_total: self.smelt_total,
            stored_xp: self.stored_xp,
        }
    }

    /// Advances furnace burn/smelt simulation by one fixed 20 TPS server tick; returns `true` if state changed.
    pub(super) fn tick_one(
        &mut self,
        slots: &mut [Option<SlotStack>],
        smelting: &SmeltingTable,
        items: &ItemRegistry,
    ) -> bool {
        let prev_burn = self.burn_remaining;
        let prev_burn_total = self.burn_total;
        let prev_smelt = self.smelt_progress;
        let prev_xp = self.stored_xp;
        let mut slots_changed = false;

        if self.burn_remaining > 0 {
            self.burn_remaining -= 1;
        }

        let active_recipe = slots[FURNACE_SLOT_INPUT]
            .and_then(|inp| smelting.recipe(inp.kind))
            .filter(|recipe| can_output_accept(slots[FURNACE_SLOT_OUTPUT], recipe.output, items));

        // Ignite next fuel item if unlit and there is a valid smeltable item with output room.
        if self.burn_remaining == 0 {
            if active_recipe.is_some()
                && let Some(fuel_stack) = slots[FURNACE_SLOT_FUEL]
            {
                let burn_ticks = smelting.fuel_ticks(fuel_stack.kind);
                if burn_ticks > 0 {
                    self.burn_remaining = burn_ticks;
                    self.burn_total = burn_ticks;
                    if fuel_stack.count == 1 {
                        slots[FURNACE_SLOT_FUEL] = smelting
                            .fuel_remainder(fuel_stack.kind)
                            .and_then(|kind| SlotStack::new(kind, 1));
                    } else {
                        // WHY: Preserve cold-pool metadata handle if a fuel stack ever carries durability wear.
                        slots[FURNACE_SLOT_FUEL] = if fuel_stack.count - 1 == 0 {
                            None
                        } else {
                            Some(SlotStack {
                                kind: fuel_stack.kind,
                                count: fuel_stack.count - 1,
                                flags: fuel_stack.flags,
                                extra: fuel_stack.extra,
                            })
                        };
                    }
                    slots_changed = true;
                }
            }
            if self.burn_remaining == 0 {
                self.burn_total = 0;
            }
        }

        match active_recipe {
            Some(recipe) if self.burn_remaining > 0 => {
                self.smelt_total = recipe.cook_ticks.max(1);
                self.smelt_progress = self.smelt_progress.saturating_add(1);
                if self.smelt_progress >= self.smelt_total {
                    self.smelt_progress = 0;
                    // Consume 1 input item.
                    if let Some(inp) = slots[FURNACE_SLOT_INPUT] {
                        slots[FURNACE_SLOT_INPUT] = SlotStack::new(inp.kind, inp.count - 1);
                    }
                    // Merge into output slot.
                    slots[FURNACE_SLOT_OUTPUT] = match slots[FURNACE_SLOT_OUTPUT] {
                        None => Some(recipe.output),
                        Some(mut out) => {
                            out.count = out.count.saturating_add(recipe.output.count);
                            Some(out)
                        }
                    };
                    self.stored_xp = self.stored_xp.saturating_add(recipe.xp as u32);
                    slots_changed = true;
                }
            }
            Some(_) => {
                // Fuel expired mid-smelt: cool down at 2x speed (matches Minecraft).
                self.smelt_progress = self.smelt_progress.saturating_sub(2);
            }
            None => {
                self.smelt_progress = 0;
            }
        }

        slots_changed
            || self.burn_remaining != prev_burn
            || self.burn_total != prev_burn_total
            || self.smelt_progress != prev_smelt
            || self.stored_xp != prev_xp
    }
}

fn can_output_accept(
    current: Option<SlotStack>,
    produced: SlotStack,
    items: &ItemRegistry,
) -> bool {
    match current {
        None => true,
        Some(existing) => {
            existing.kind == produced.kind
                && (existing.count as u16) + (produced.count as u16)
                    <= produced.kind.max_stack(items) as u16
        }
    }
}
