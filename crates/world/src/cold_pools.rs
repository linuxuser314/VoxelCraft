use std::num::{NonZeroU16, NonZeroU32};

/// Per-chunk dense cold arena keyed by `NonZeroU16` (`1..=65535`; `0` reserved for `None`).
// WHY: Chunk-local indexing keeps hot per-voxel cold handles at 2 bytes (`Option<NonZeroU16>`)
// without imposing a global 65,535 cap across the entire loaded world.
#[derive(Clone, Debug)]
pub struct ChunkSlabPool<T> {
    // Index 0 is a sentinel so real handles start at 1 (`NonZeroU16`).
    slots: Vec<Option<T>>,
    free_list: Vec<NonZeroU16>,
}

impl<T> Default for ChunkSlabPool<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ChunkSlabPool<T> {
    pub fn new() -> Self {
        Self {
            slots: vec![None],
            free_list: Vec::new(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.slots.len().saturating_sub(1) - self.free_list.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn insert(&mut self, value: T) -> Option<NonZeroU16> {
        if let Some(handle) = self.free_list.pop() {
            self.slots[handle.get() as usize] = Some(value);
            return Some(handle);
        }
        let next_idx = self.slots.len();
        if next_idx > u16::MAX as usize {
            return None;
        }
        self.slots.push(Some(value));
        NonZeroU16::new(next_idx as u16)
    }

    #[inline]
    pub fn get(&self, handle: NonZeroU16) -> Option<&T> {
        self.slots.get(handle.get() as usize)?.as_ref()
    }

    #[inline]
    pub fn get_mut(&mut self, handle: NonZeroU16) -> Option<&mut T> {
        self.slots.get_mut(handle.get() as usize)?.as_mut()
    }

    pub fn remove(&mut self, handle: NonZeroU16) -> Option<T> {
        let taken = self.slots.get_mut(handle.get() as usize)?.take()?;
        self.free_list.push(handle);
        Some(taken)
    }
}

/// World-scoped dense cold arena keyed by `NonZeroU32` (`1..=u32::MAX`; `0` reserved for `None`).
// WHY: Separates cold state (furnaces, durability, item metadata) by type so small entries
// never pay the stride of large container structs, while scaling beyond 65k world-wide entries.
#[derive(Clone, Debug)]
pub struct WorldSlabPool<T> {
    // Index 0 is a sentinel so real handles start at 1 (`NonZeroU32`).
    slots: Vec<Option<T>>,
    free_list: Vec<NonZeroU32>,
}

impl<T> Default for WorldSlabPool<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> WorldSlabPool<T> {
    pub fn new() -> Self {
        Self {
            slots: vec![None],
            free_list: Vec::new(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.slots.len().saturating_sub(1) - self.free_list.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn insert(&mut self, value: T) -> Option<NonZeroU32> {
        if let Some(handle) = self.free_list.pop() {
            self.slots[handle.get() as usize] = Some(value);
            return Some(handle);
        }
        let next_idx = self.slots.len();
        let next_u32 = u32::try_from(next_idx).ok()?;
        let handle = NonZeroU32::new(next_u32)?;
        self.slots.push(Some(value));
        Some(handle)
    }

    #[inline]
    pub fn get(&self, handle: NonZeroU32) -> Option<&T> {
        self.slots.get(handle.get() as usize)?.as_ref()
    }

    #[inline]
    pub fn get_mut(&mut self, handle: NonZeroU32) -> Option<&mut T> {
        self.slots.get_mut(handle.get() as usize)?.as_mut()
    }

    pub fn remove(&mut self, handle: NonZeroU32) -> Option<T> {
        let taken = self.slots.get_mut(handle.get() as usize)?.take()?;
        self.free_list.push(handle);
        Some(taken)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FurnaceColdState {
    pub burn_remaining_ticks: u16,
    pub burn_max_ticks: u16,
    pub cook_progress_ticks: u16,
    pub cook_total_ticks: u16,
    pub stored_xp: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemColdMeta {
    pub custom_name: Option<Box<str>>,
    pub enchant_level: u8,
}

/// Per-world typed cold pools owned by a single simulation/runtime instance.
#[derive(Clone, Debug, Default)]
pub struct WorldColdPools {
    pub durability: WorldSlabPool<u16>,
    pub furnaces: WorldSlabPool<FurnaceColdState>,
    pub item_meta: WorldSlabPool<ItemColdMeta>,
}

impl WorldColdPools {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_slab_pool_reuses_handles_and_preserves_niche() {
        assert_eq!(
            std::mem::size_of::<Option<NonZeroU16>>(),
            std::mem::size_of::<u16>()
        );
        let mut pool = ChunkSlabPool::<u16>::new();
        let h1 = pool.insert(100).unwrap();
        let h2 = pool.insert(200).unwrap();
        assert_ne!(h1, h2);
        assert_eq!(pool.len(), 2);
        assert_eq!(pool.get(h1), Some(&100));
        assert_eq!(pool.remove(h1), Some(100));
        assert_eq!(pool.len(), 1);
        let h3 = pool.insert(300).unwrap();
        assert_eq!(h3, h1);
        assert_eq!(pool.get(h2), Some(&200));
        assert_eq!(pool.get(h3), Some(&300));
    }

    #[test]
    fn world_slab_pool_reuses_handles_and_preserves_niche() {
        assert_eq!(
            std::mem::size_of::<Option<NonZeroU32>>(),
            std::mem::size_of::<u32>()
        );
        let mut pool = WorldSlabPool::<u16>::new();
        let h1 = pool.insert(10).unwrap();
        let h2 = pool.insert(20).unwrap();
        assert_ne!(h1, h2);
        assert_eq!(pool.len(), 2);
        assert_eq!(pool.remove(h1), Some(10));
        assert_eq!(pool.len(), 1);
        let h3 = pool.insert(30).unwrap();
        assert_eq!(h3, h1);
        assert_eq!(pool.get(h2), Some(&20));
        assert_eq!(pool.get(h3), Some(&30));
    }
}
