# VoxelCraft Data-Oriented Architecture: `ItemUuid` / Tagged Enum & `.rodata` ROM Blueprint

> **Design Philosophy:** Apply RTL and embedded systems principles—register-sized values (`4` and `8` bytes), hot/cold data splitting without enum stride bloat, compile-time `.rodata` LUTs, zero runtime string parsing in hot loops, and strict ARM64 / RISC-V / `wasm32` target cleanliness.

---

## 1. Core Architectural Pillars

1. **Exact Register-Sized Hot Values (`Block` = 4B, `SlotStack` = 8B):**
   - Every voxel in a chunk (`Block`) fits inside **one 32-bit word** (`4` bytes), keeping a full `16 × 256 × 16` (`65,536`-voxel) chunk column at **256 KB** (`256 MB` for `1,000` loaded columns; `0` bytes for `AIR_CHUNK`), while every inventory/world item stack (`SlotStack`) fits inside **one 64-bit register** (`8` bytes):
     ```rust
     const _: () = assert!(std::mem::size_of::<Block>() == 4);
     const _: () = assert!(std::mem::size_of::<Item>() == 4);
     const _: () = assert!(std::mem::size_of::<SlotStack>() == 8);
     ```
   - On ARM64 (Apple A18 Pro) and RISC-V (`RV64`), loading, passing, and branching on `Block` (`ldr w0` / `lw a0`) or `SlotStack` (`ldr x0` / `ld a0`) compiles to single-cycle register instructions with zero heap pointer chasing.

2. **Hot / Cold Data Splitting via Niche-Optimized `Option<NonZeroU16>` + Typed Cold Arenas:**
   - Common blocks (`Air`, `Stone`, `Stairs`, combinatorial pistons/tools) and plain item stacks (`64x Cobblestone`, `16x Cooked Porkchop`) carry **zero** out-of-band allocations.
   - Stateful instances carry a 2-byte `extra: Option<NonZeroU16>` handle (`None` encodes as `0x0000` via Rust niche optimization, supporting `65,535` active stateful blocks/items per world—or `NonZeroU32` if `Item` is 2 bytes).
   - Instead of one giant `Vec<ExtraData>` where 2-byte `Durability` entries pay the 216-byte stride of a 27-slot `Chest`, cold state lives in **separate typed arenas** (`DurabilityPool`, `ChestPool`, `FurnacePool`, `MetaPool`) so every pool stays tightly packed in cache.

3. **Compile-Time `.rodata` Master ROM (`assetgen` Checked-In Generated `.rs` + `include_bytes!`):**
   - `assetgen` acts as an explicit offline/dev generator that writes **checked-in generated `.rs` source files** (`crates/world/src/generated_rom.rs` and `crates/render/src/generated_assets.rs`) plus pre-baked RGBA texture atlas blobs loaded via `include_bytes!`.
   - **Why checked-in generated `.rs` + `include_bytes!`:** `cargo check` and `wasm32-unknown-unknown` builds work out of the box with zero `build.rs` dependency cycles, zero runtime `std::fs` reads, zero `serde` / JSON parsing overhead, and compile-time errors for missing textures or invalid recipe IDs.
   - Runtime string lookups (`slug`) are strictly restricted to `/give` chat commands, Creative/Recipe search bars, and optional external datapack overlays.

---

## 2. Hot Data Layouts (`Block`, `Item`, `SlotStack`)

### A. `Block` Tagged Enum (Exact `4` Bytes)
`Block` uses a compact discriminant + 2-byte payload so combinatorial variants and `Option<NonZeroU16>` handles stay strictly within 4 bytes:

```rust
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Air, // Discriminant 0 so zeroed memory is Air
    Stone,
    Cobblestone,
    Dirt,
    GrassBlock { snowy: bool },
    Log { wood: WoodKind, axis: Axis },
    Planks { wood: WoodKind },
    Stairs { mat: StairMat, facing: Dir4, half: Half },
    Slab { mat: SlabMat, kind: SlabKind },
    Piston { facing: Dir6, extended: bool, body: StoneKind, trim: MetalKind },
    Fluid { kind: FluidKind, level: u8, falling: bool },
    // Stateful blocks carry a 2-byte niche-optimized handle into typed cold pools:
    Chest { facing: Dir4, extra: Option<NonZeroU16> },
    Furnace { facing: Dir4, lit: bool, extra: Option<NonZeroU16> },
    ShulkerBox { color: DyeColor, facing: Dir6, extra: Option<NonZeroU16> },
}
```
- **Inlined Bit/Trait Queries:** Helper methods (`#[inline(always)]`) such as `is_air()`, `is_solid()`, `is_fluid()`, `mesh_shape()`, and `rom_id()` compile to 1–2 instructions and give the GPU chunk mesher full geometric and material fidelity without bit-width bottlenecks.

### B. `Item` Tagged Enum (`4` Bytes) & `SlotStack` (`8` Bytes)
Items use a 4-byte combinatorial `enum` (`Shovel { head: MetalKind, handle: WoodKind }`, `BlockItem(Block)`, `Food(FoodKind)`, `XpOrb`), packed alongside `count`, `flags`, and `extra` into an exact 8-byte `SlotStack`:

```rust
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SlotStack {
    pub item: Item,                // 4 bytes (combinatorial material/type discriminant)
    pub count: u8,                 // 1 byte  (1..=64)
    pub flags: u8,                 // 1 byte  (glint, locked, etc.)
    pub extra: Option<NonZeroU16>, // 2 bytes (0 = None; 1..=65535 = cold pool handle)
}
```
> **Register-Budget Math:** `4B (Item) + 1B (count) + 1B (flags) + 2B (Option<NonZeroU16>) == 8 bytes` with zero internal padding.

---

## 3. Master `.rodata` ROM & Read-Only Lookup Tables

Every base block/item archetype maps via a dense numeric `RomId(u16)` (`0..=65535`) into contiguous `.rodata` arrays emitted into `generated_rom.rs` and `generated_assets.rs` by `assetgen`:

| ROM Table | Generated File & Crates | Contents | Access Pattern |
| :--- | :--- | :--- | :--- |
| `MASTER_ROM: &[RomEntry]` | `crates/world/src/generated_rom.rs` (`world`, `server`, `client-ui`) | `slug: &'static str`, `display_name: &'static str`, `max_stack: u8`, `hardness: f32`, `preferred_tool: ToolKind`, `min_tier: u8`, `food: Option<FoodSpec>` | Direct `O(1)` slice index via `rom_id as usize` (zero string hashing) |
| `RENDER_LUT: &[RenderSpec]` | `crates/render/src/generated_assets.rs` (`render`, `client-ui`) | `face_textures: [u16; 6]` (`D2Array` layer indices), `render_pass` (`Opaque`/`Cutout`/`Translucent`), `emissive: u8`, `tint_mode` | Direct `O(1)` slice index during chunk meshing & UI icon draw |
| `MOB_ROM: &[MobDef]` | `crates/world/src/generated_rom.rs` (`world`, `server`, `render`) | `slug`, `hitbox: [f32; 2]`, `model_id`, `behaviors: &'static [MobBehavior]` (recursive `.rodata` enum tree—zero `Box`/`Vec`) | Direct `O(1)` index per entity archetype |
| `SLUG_INDEX: &[(&'static str, RomId)]` | `crates/world/src/generated_rom.rs` (`server`, `client-ui`) | Sorted `(slug, RomId)` pairs in `.rodata` | Binary search (`binary_search_by_key`) used **only** for `/give` and search bars |

---

## 4. Typed Cold Arenas (`WorldColdPools`) & Thread Ownership

To eliminate enum stride bloat (so 2-byte tool damage never wastes 216-byte chest slots), stateful instances index into separate, tightly packed typed pools owned per `WorldRuntime`:

```rust
pub struct WorldColdPools {
    pub durability: SlabPool<u16>,                    // 2B per damaged tool/armor
    pub furnaces: SlabPool<FurnaceState>,             // 28B per active furnace (3 slots + timers)
    pub chests: SlabPool<[Option<SlotStack>; 27]>,    // 216B per Chest, Barrel, or Shulker Box
    pub item_meta: SlabPool<ItemMeta>,                // Anvil custom name / enchantment list
}
```

### Zero-Contention Threading Model
- **Per-World Ownership (`WorldRuntime`):** Each active dimension/world (`Overworld`, `Nether`, `End`, `Skyblock`, `Superflat`) runs on its own simulation loop and owns its `WorldColdPools` locally—eliminating `Mutex` locks and atomic contention during 20 TPS ticks.
- **Chunk-Bundled Entities & Storage:** Each `Chunk` (`CHUNK_VOLUME = 65,536` voxels per `16 × 256 × 16` column, or `4,096` per `16³` sub-chunk) owns its voxel array alongside its local `Vec<DropEntity>` and `Vec<MobEntity>`. Crossing a `16`-block chunk boundary moves the entity between chunk `Vec`s at tick end, and unloading/saving a chunk serializes its blocks, referenced cold-pool records, drops, and mobs as one atomic unit.
- **GPU & UI Isolation:** `render` and `rayon` mesh workers **never** touch `WorldColdPools`—they read only `Block` enums and `RENDER_LUT`. `client-ui` receives lightweight `ContainerSnapshot` / tooltip packets only when the player opens or modifies a slot.

---

## 5. Workspace Crate DAG & Target Portability

Keep dependencies strictly one-way (acyclic) as the workspace scales to 8 crates:

```text
assetgen (offline/dev codegen -> emits generated_rom.rs, generated_assets.rs, & baked atlas blobs)
   │
   ▼
 world (4B Block/Item & 8B SlotStack enums, Master ROM types, physics, WorldColdPools)
   ├──► worldgen (WorldGenerator trait: Overworld, Nether, End, Skyblock, Superflat)
   ├──► world-save (WorldStorage trait: fs-save, web-save IndexedDB, cloud-save)
   │
   ▼
 server (multi-world WorldRuntime ticks, chunk-bundled entities, combat/vitals)
   ├──► render (pure wgpu pipelines, chunk meshers, D2Array textures, entity boxes)
   ├──► client-ui (menus, HUD, inventory screens, optional native compile flags)
   │
   ▼
 client (binary entry point wiring server/network + render + client-ui)
```

### Target Rules (`ARM64`, `RISC-V`, `wasm32`)
- **No `serde` or `std::fs` in core simulation/render paths:** Base registries live in `.rodata` via checked-in generated `.rs` files + `include_bytes!`; optional external mod/datapack loaders live behind feature flags.
- **Platform Gates:** Gate `rayon` and `std::thread` behind `#[cfg(not(target_arch = "wasm32"))]` so `world`, `worldgen`, `world-save`, and `render` compile cleanly to `wasm32-unknown-unknown`.
- **Optional CPU Native Optimization:** Keep distributed `--release` builds portable across baseline ARMv8/RV64 targets, exposing `RUSTFLAGS="-C target-cpu=native"` purely as an opt-in local build flag for power users.

---

## 6. Incremental Migration Roadmap (Strictly One Seam Per Pass)

1. Stabilize Current Gameplay Loop First: Finish wiring raw_porkchop drops + shared MobBody fall damage so the Survival food/combat loop is 100% playable.
2. Introduce Block (4B), Item (4B) & SlotStack (8B) Enums + Typed Cold Pools (crates/world): Add compile-time size_of assertions and unit tests in crates/world first before touching assetgen or render.
3. Emit Checked-In .rodata ROM Files from assetgen: Generate crates/world/src/generated_rom.rs and crates/render/src/generated_assets.rs (+ include_bytes! texture atlases), removing runtime std::fs JSON parsing from world, server, and client.
4. Bundle Entities into Chunks & Extract crates/world-save: Move DropEntity / MobEntity buckets into Chunk and implement WorldStorage (fs-save first, web-save next).
5. Extract crates/render & crates/client-ui: Split pure wgpu rendering from egui menus/HUD to unlock fast incremental builds and 1-click WebAssembly deployment.