use crate::{BLOCK_AIR, BlockRegistry, DropKind, ItemRegistry};

use super::DEFAULT_BLOCK_MAX_STACK;

/// Any holdable inventory entry (placeable block or non-block item).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Block(u8),
    Item(u16),
}

impl ItemKind {
    #[inline]
    pub const fn from_drop_kind(kind: DropKind) -> Option<Self> {
        match kind {
            DropKind::Block(id) => Some(Self::Block(id)),
            DropKind::Item(id) => Some(Self::Item(id)),
            DropKind::Xp => None,
        }
    }

    #[inline]
    pub const fn to_drop_kind(self) -> DropKind {
        match self {
            Self::Block(id) => DropKind::Block(id),
            Self::Item(id) => DropKind::Item(id),
        }
    }

    #[inline]
    pub const fn block_id(self) -> Option<u8> {
        match self {
            Self::Block(id) => Some(id),
            Self::Item(_) => None,
        }
    }

    #[inline]
    pub const fn item_id(self) -> Option<u16> {
        match self {
            Self::Item(id) => Some(id),
            Self::Block(_) => None,
        }
    }

    #[inline]
    pub fn is_valid(self, blocks: &BlockRegistry, items: &ItemRegistry) -> bool {
        match self {
            Self::Block(id) => id != BLOCK_AIR && blocks.get(id).defined,
            Self::Item(id) => items.get(id).is_some(),
        }
    }

    #[inline]
    pub fn max_stack(self, items: &ItemRegistry) -> u8 {
        match self {
            Self::Block(_) => DEFAULT_BLOCK_MAX_STACK,
            Self::Item(id) => items.max_stack(id).clamp(1, u8::MAX as u16) as u8,
        }
    }

    /// Returns maximum durability uses (`0` for blocks and non-durable items).
    #[inline]
    pub fn max_durability(self, items: &ItemRegistry) -> u16 {
        match self {
            Self::Block(_) => 0,
            Self::Item(id) => items.max_durability(id),
        }
    }
}

/// Non-empty register-sized (8-byte) stack stored in an inventory slot or held on the UI cursor.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotStack {
    pub kind: ItemKind,
    pub count: u8,
    pub flags: u8,
    // WHY: Niche-optimized `Option<NonZeroU16>` (2 bytes) indexes into `WorldColdPools`
    // only for damaged/named/container stacks; plain stacks stay 0-allocation.
    pub extra: Option<std::num::NonZeroU16>,
}

const _: () = assert!(std::mem::size_of::<SlotStack>() == 8);

impl SlotStack {
    #[inline]
    pub const fn new(kind: ItemKind, count: u8) -> Option<Self> {
        if count == 0 {
            None
        } else {
            Some(Self {
                kind,
                count,
                flags: 0,
                extra: None,
            })
        }
    }

    /// Creates a stack with durability wear allocated in `pools` (`0` damage stays unallocated).
    #[inline]
    pub fn with_damage(
        pools: &mut crate::WorldColdPools,
        kind: ItemKind,
        count: u8,
        damage: u16,
    ) -> Option<Self> {
        if count == 0 {
            return None;
        }
        let extra = if damage > 0 {
            pools
                .durability
                .insert(damage)
                .and_then(|h| std::num::NonZeroU16::new(h.get() as u16))
        } else {
            None
        };
        Some(Self {
            kind,
            count,
            flags: 0,
            extra,
        })
    }

    /// Returns accumulated durability wear stored in `pools`, or `0` for undamaged/plain stacks.
    #[inline]
    pub fn damage(self, pools: &crate::WorldColdPools) -> u16 {
        self.extra
            .and_then(|h| std::num::NonZeroU32::new(h.get() as u32))
            .and_then(|h| pools.durability.get(h).copied())
            .unwrap_or(0)
    }

    /// Returns `true` if `self` and `other` can legally merge into one stack.
    /// Damaged tools/armor (`extra.is_some()`) never stack with differently damaged items.
    #[inline]
    pub fn can_stack_with(&self, other: &Self) -> bool {
        self.kind == other.kind && self.extra == other.extra
    }

    /// Returns `true` if this stack carries any durability wear (`extra.is_some()`).
    #[inline]
    pub const fn is_damaged(&self) -> bool {
        self.extra.is_some()
    }

    /// Returns remaining durability fraction in `[0.0, 1.0]` for durable items, or `None` if non-durable.
    #[inline]
    pub fn durability_fraction(
        &self,
        pools: &crate::WorldColdPools,
        items: &ItemRegistry,
    ) -> Option<f32> {
        let max_dur = self.kind.max_durability(items);
        if max_dur == 0 {
            return None;
        }
        let remaining = max_dur.saturating_sub(self.damage(pools));
        Some((remaining as f32 / max_dur as f32).clamp(0.0, 1.0))
    }

    /// Applies `amount` durability wear using `pools`. Frees the cold-pool handle when the
    /// item breaks (`next_damage >= max_durability`) and returns `None` if the stack is depleted.
    pub fn apply_wear(
        mut self,
        pools: &mut crate::WorldColdPools,
        amount: u16,
        items: &ItemRegistry,
    ) -> Option<Self> {
        let max_dur = self.kind.max_durability(items);
        if max_dur == 0 || amount == 0 {
            return Some(self);
        }
        let next_damage = self.damage(pools).saturating_add(amount);
        if next_damage >= max_dur {
            if let Some(h) = self.extra.take()
                && let Some(h32) = std::num::NonZeroU32::new(h.get() as u32)
            {
                pools.durability.remove(h32);
            }
            return Self::new(self.kind, self.count - 1);
        }
        match self.extra {
            Some(h) => {
                if let Some(h32) = std::num::NonZeroU32::new(h.get() as u32)
                    && let Some(slot) = pools.durability.get_mut(h32)
                {
                    *slot = next_damage;
                }
            }
            None => {
                self.extra = pools
                    .durability
                    .insert(next_damage)
                    .and_then(|h| std::num::NonZeroU16::new(h.get() as u16));
            }
        }
        Some(self)
    }
}
