use crate::{BlockRegistry, GameMode, ItemRegistry};

use super::{
    CreativeCatalogAction, HOTBAR_SLOTS, INVENTORY_SLOTS, ItemKind, PlayerInventory,
    SlotClickAction, SlotDelta, SlotStack,
};

impl PlayerInventory {
    /// Handles a mouse/hotkey interaction on one of the 36 inventory slots.
    /// Returns `(changed, deltas)`.
    pub fn click_slot(
        &mut self,
        slot_idx: u8,
        action: SlotClickAction,
        mode: GameMode,
        items: &ItemRegistry,
    ) -> (bool, Vec<SlotDelta>) {
        if mode == GameMode::Spectator || (slot_idx as usize) >= INVENTORY_SLOTS {
            return (false, Vec::new());
        }

        let idx = slot_idx as usize;
        let prev_cursor = self.cursor;
        let mut deltas = Vec::new();

        match action {
            SlotClickAction::Left => match (self.cursor, self.slots[idx]) {
                (None, None) => {}
                (None, Some(slot_stack)) => {
                    self.cursor = Some(slot_stack);
                    self.slots[idx] = None;
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: None,
                    });
                }
                (Some(cur), None) => {
                    self.slots[idx] = Some(cur);
                    self.cursor = None;
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: Some(cur),
                    });
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.can_stack_with(&slot_stack) {
                        let max = cur.kind.max_stack(items);
                        let space = max.saturating_sub(slot_stack.count);
                        if space > 0 {
                            let add = cur.count.min(space);
                            slot_stack.count += add;
                            self.slots[idx] = Some(slot_stack);
                            self.cursor = if cur.count - add == 0 {
                                None
                            } else {
                                Some(SlotStack {
                                    kind: cur.kind,
                                    count: cur.count - add,
                                    flags: cur.flags,
                                    extra: cur.extra,
                                })
                            };
                            deltas.push(SlotDelta {
                                slot: slot_idx,
                                stack: Some(slot_stack),
                            });
                        }
                    } else {
                        self.slots[idx] = Some(cur);
                        self.cursor = Some(slot_stack);
                        deltas.push(SlotDelta {
                            slot: slot_idx,
                            stack: Some(cur),
                        });
                    }
                }
            },
            SlotClickAction::Right => match (self.cursor, self.slots[idx]) {
                (None, None) => {}
                (None, Some(slot_stack)) => {
                    // Pick up ceiling half into cursor, leave floor half in slot.
                    let take = slot_stack.count.div_ceil(2);
                    let remain = slot_stack.count - take;
                    self.cursor = if take == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: slot_stack.kind,
                            count: take,
                            flags: slot_stack.flags,
                            extra: slot_stack.extra,
                        })
                    };
                    let next_slot = if remain == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: slot_stack.kind,
                            count: remain,
                            flags: slot_stack.flags,
                            extra: slot_stack.extra,
                        })
                    };
                    self.slots[idx] = next_slot;
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: next_slot,
                    });
                }
                (Some(cur), None) => {
                    let placed = SlotStack {
                        kind: cur.kind,
                        count: 1,
                        flags: cur.flags,
                        extra: cur.extra,
                    };
                    self.slots[idx] = Some(placed);
                    self.cursor = if cur.count - 1 == 0 {
                        None
                    } else {
                        Some(SlotStack {
                            kind: cur.kind,
                            count: cur.count - 1,
                            flags: cur.flags,
                            extra: cur.extra,
                        })
                    };
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: Some(placed),
                    });
                }
                (Some(cur), Some(mut slot_stack)) => {
                    if cur.can_stack_with(&slot_stack) {
                        let max = cur.kind.max_stack(items);
                        if slot_stack.count < max {
                            slot_stack.count += 1;
                            self.slots[idx] = Some(slot_stack);
                            self.cursor = if cur.count - 1 == 0 {
                                None
                            } else {
                                Some(SlotStack {
                                    kind: cur.kind,
                                    count: cur.count - 1,
                                    flags: cur.flags,
                                    extra: cur.extra,
                                })
                            };
                            deltas.push(SlotDelta {
                                slot: slot_idx,
                                stack: Some(slot_stack),
                            });
                        }
                    } else {
                        self.slots[idx] = Some(cur);
                        self.cursor = Some(slot_stack);
                        deltas.push(SlotDelta {
                            slot: slot_idx,
                            stack: Some(cur),
                        });
                    }
                }
            },
            SlotClickAction::ShiftLeft => {
                if let Some(src) = self.slots[idx] {
                    let target_range = if idx < HOTBAR_SLOTS {
                        HOTBAR_SLOTS..INVENTORY_SLOTS
                    } else {
                        0..HOTBAR_SLOTS
                    };
                    let max = src.kind.max_stack(items);
                    let mut remaining = src.count;

                    // Merge into matching partial stacks (same kind + extra) in target section first.
                    for dst_idx in target_range.clone() {
                        if remaining == 0 {
                            break;
                        }
                        if let Some(dst) = self.slots[dst_idx].as_mut()
                            && dst.can_stack_with(&src)
                            && dst.count < max
                        {
                            let add = remaining.min(max - dst.count);
                            dst.count += add;
                            remaining -= add;
                            deltas.push(SlotDelta {
                                slot: dst_idx as u8,
                                stack: Some(*dst),
                            });
                        }
                    }

                    // Fill empty slots in target section.
                    for dst_idx in target_range {
                        if remaining == 0 {
                            break;
                        }
                        if self.slots[dst_idx].is_none() {
                            let add = remaining.min(max);
                            let next = Some(SlotStack {
                                kind: src.kind,
                                count: add,
                                flags: src.flags,
                                extra: src.extra,
                            });
                            self.slots[dst_idx] = next;
                            remaining -= add;
                            deltas.push(SlotDelta {
                                slot: dst_idx as u8,
                                stack: next,
                            });
                        }
                    }

                    if remaining != src.count {
                        let next_src = if remaining == 0 {
                            None
                        } else {
                            Some(SlotStack {
                                kind: src.kind,
                                count: remaining,
                                flags: src.flags,
                                extra: src.extra,
                            })
                        };
                        self.slots[idx] = next_src;
                        deltas.push(SlotDelta {
                            slot: slot_idx,
                            stack: next_src,
                        });
                    }
                }
            }
            SlotClickAction::Middle => {
                // Creative middle-click clones a full stack of the clicked slot onto an empty cursor.
                if mode == GameMode::Creative
                    && self.cursor.is_none()
                    && let Some(slot_stack) = self.slots[idx]
                {
                    let max = slot_stack.kind.max_stack(items);
                    self.cursor = Some(SlotStack {
                        kind: slot_stack.kind,
                        count: max,
                        flags: slot_stack.flags,
                        extra: slot_stack.extra,
                    });
                }
            }
            SlotClickAction::SwapHotbar(hotbar_idx) => {
                let hb = hotbar_idx as usize;
                if hb < HOTBAR_SLOTS && hb != idx && self.slots[hb] != self.slots[idx] {
                    self.slots.swap(idx, hb);
                    deltas.push(SlotDelta {
                        slot: slot_idx,
                        stack: self.slots[idx],
                    });
                    deltas.push(SlotDelta {
                        slot: hotbar_idx,
                        stack: self.slots[hb],
                    });
                }
            }
        }

        let changed = !deltas.is_empty() || self.cursor != prev_cursor;
        if changed {
            self.bump_revision();
        }
        (changed, deltas)
    }

    /// Executes a Creative catalog action (caller must verify `GameMode::Creative`).
    /// Returns `(changed, deltas)`.
    pub fn creative_catalog(
        &mut self,
        action: CreativeCatalogAction,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> (bool, Vec<SlotDelta>) {
        let prev_cursor = self.cursor;

        match action {
            CreativeCatalogAction::TakeToCursor { kind, full_stack } => {
                if !kind.is_valid(blocks, items) {
                    return (false, Vec::new());
                }
                let max = kind.max_stack(items);
                match self.cursor {
                    None => {
                        self.cursor = Some(SlotStack {
                            kind,
                            count: if full_stack { max } else { 1 },
                            flags: 0,
                            extra: None,
                        });
                    }
                    Some(mut cur) if cur.kind == kind && cur.extra.is_none() => {
                        cur.count = if full_stack {
                            max
                        } else {
                            cur.count.saturating_add(1).min(max)
                        };
                        self.cursor = Some(cur);
                    }
                    Some(_) => {
                        // WHY: Clicking the Creative catalog while holding a different item
                        // deletes the cursor stack, matching Minecraft's Creative tab workflow.
                        self.cursor = None;
                    }
                }
            }
            CreativeCatalogAction::QuickMoveToInventory { kind } => {
                if !kind.is_valid(blocks, items) {
                    return (false, Vec::new());
                }
                let max = kind.max_stack(items) as u16;
                let (_, inserted) = self.insert_stack(kind, max, items);
                return (!inserted.is_empty(), inserted);
            }
            CreativeCatalogAction::TrashCursor => {
                self.cursor = None;
            }
        }

        let changed = self.cursor != prev_cursor;
        if changed {
            self.bump_revision();
        }
        (changed, Vec::new())
    }

    /// Authoritative middle-click pick-block behavior for Survival & Creative.
    /// Returns `(changed, deltas, selected_changed)`.
    pub fn pick_block(
        &mut self,
        block_id: u8,
        mode: GameMode,
        blocks: &BlockRegistry,
        items: &ItemRegistry,
    ) -> (bool, Vec<SlotDelta>, bool) {
        let kind = ItemKind::Block(block_id);
        if mode == GameMode::Spectator || !kind.is_valid(blocks, items) {
            return (false, Vec::new(), false);
        }

        // 1. If the block is already on the hotbar, just select that hotbar slot.
        for hb in 0..HOTBAR_SLOTS {
            if self.slots[hb].is_some_and(|s| s.kind == kind) {
                let selected_changed = self.select_hotbar(hb as u8);
                return (selected_changed, Vec::new(), selected_changed);
            }
        }

        // 2. Survival: pull an existing stack from main storage (9..36) into hotbar.
        if mode == GameMode::Survival {
            let Some(main_idx) = (HOTBAR_SLOTS..INVENTORY_SLOTS)
                .find(|&i| self.slots[i].is_some_and(|s| s.kind == kind))
            else {
                return (false, Vec::new(), false);
            };
            let target_hb = (0..HOTBAR_SLOTS)
                .find(|&i| self.slots[i].is_none())
                .unwrap_or(self.selected_hotbar as usize);
            self.slots.swap(target_hb, main_idx);
            let selected_changed = self.selected_hotbar != target_hb as u8;
            self.selected_hotbar = target_hb as u8;
            self.bump_revision();
            let deltas = vec![
                SlotDelta {
                    slot: target_hb as u8,
                    stack: self.slots[target_hb],
                },
                SlotDelta {
                    slot: main_idx as u8,
                    stack: self.slots[main_idx],
                },
            ];
            return (true, deltas, selected_changed);
        }

        // 3. Creative: place a full stack into an empty hotbar slot (or active hotbar slot).
        let target_hb = if self.slots[self.selected_hotbar as usize].is_none() {
            self.selected_hotbar as usize
        } else {
            (0..HOTBAR_SLOTS)
                .find(|&i| self.slots[i].is_none())
                .unwrap_or(self.selected_hotbar as usize)
        };
        let stack = Some(SlotStack {
            kind,
            count: kind.max_stack(items),
            flags: 0,
            extra: None,
        });
        self.slots[target_hb] = stack;
        let selected_changed = self.selected_hotbar != target_hb as u8;
        self.selected_hotbar = target_hb as u8;
        self.bump_revision();
        let deltas = vec![SlotDelta {
            slot: target_hb as u8,
            stack,
        }];
        (true, deltas, selected_changed)
    }
}
