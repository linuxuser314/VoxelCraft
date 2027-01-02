use world::{
    ChunkData, ChunkPos, ContainerAction, ContainerSlot, ContainerSnapshot, CraftingSnapshot,
    CreativeCatalogAction, DragDistributeMode, DropKind, DropSnapshot, DropUpdate, GameMode,
    InventorySnapshot, MobSnapshot, MobUpdate, SlotClickAction, SlotDelta, SlotStack,
};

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
    TakeDamage {
        amount: u8,
    },
    AttackMob {
        id: u64,
    },
    StartMining {
        pos: [i32; 3],
    },
    CancelMining,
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
    ColumnLoaded {
        cx: i32,
        cz: i32,
    },
    ChunkUnloaded(ChunkPos),
    BlockChanged {
        pos: [i32; 3],
        block_id: u8,
    },
    DropSpawned(DropSnapshot),
    DropsUpdated(Vec<DropUpdate>),
    DropsRemoved(Vec<u64>),
    DropPickedUp {
        id: u64,
        kind: DropKind,
        count: u16,
    },
    MobSpawned(MobSnapshot),
    MobsUpdated(Vec<MobUpdate>),
    MobsRemoved(Vec<u64>),
    GameModeChanged(GameMode),
    PlayerHealthChanged {
        health: u8,
    },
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
