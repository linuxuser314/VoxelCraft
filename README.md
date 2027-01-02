# VoxelCraft

A fast, data-oriented 3D voxel sandbox and survival engine written in Rust on top of wgpu, winit, and egui. This README is the **single source of truth** for the project's current state, architecture, and roadmap.

> **Current Status:** Active early prototype (~23.8k lines of Rust across 67 files / 5 crates). Core world generation, multi-pass wgpu rendering, .rodata ROM + cold-pool storage, swept-AABB physics, Survival/Creative/Spectator modes, dropped item & XP orb entities, inventory management, 2x2 / 3x3 crafting, furnaces, and mob rendering foundations are in place. Mobs AI, Survival vitals, fluid simulation, and Nether/End progression are in active development.
>
> **Platform Note:** Currently developed and tested exclusively on **macOS** (Apple Silicon / Metal). Windows (DX12/Vulkan) and Linux (Vulkan/Wayland/X11) should compile via wgpu, though they are not yet tested.

---

## Architecture & Crates

VoxelCraft uses a 5-crate Cargo workspace with a compile-time .rodata ROM generated offline by assetgen (no runtime JSON parsing in hot loops):

| Crate | Responsibility |
| :--- | :--- |
| crates/assetgen | Offline/dev generator emitting checked-in .rs ROM/asset tables (blocks_natural, blocks_wood_crops, blocks_workstations, items_food_tools, items_materials, canvas). |
| crates/world | Core simulation data: Block/Item types, generated_rom.rs, cold_pools.rs, dense chunk storage, mob.rs physics, drops.rs, inventory/, container/, crafting/, and defs/ (recipes, smelting, tags). |
| crates/worldgen | Stateless parallel column generation via rayon (noise.rs, terrain.rs, trees.rs) including biomes, caves, ravines, ores, and haloed trees. |
| crates/server | Dedicated authoritative voxel-server thread (lib.rs, containers.rs, protocol.rs) handling simulation, container sync, drops, and client/server messaging. |
| crates/client | wgpu renderer (render/: terrain, drops.rs, mobs.rs, pipelines.rs, mesh.rs, textures.rs, camera.rs, generated_assets.rs), interaction.rs, player.rs, telemetry.rs, and egui UI (ui/: hud.rs, inventory_screen.rs, containers.rs, debug_overlay.rs, chat.rs, pause.rs, icons.rs, overlays.rs). |

---

## Features

- **Data-Oriented ROM & Cold Pools:** Compile-time generated_rom.rs and generated_assets.rs tables paired with typed cold_pools.rs arenas for stateful blocks/items.
- **Custom wgpu Voxel & Entity Pipeline:**
  - 8-byte bit-packed voxel vertices with frustum culling, distance fog, and mipmapped D2Array block/item textures.
  - Separate opaque, alpha-tested cutout, and back-to-front translucent render passes plus target wireframe outline.
  - GPU-instanced dropped 3D block cubes, 2D item sprites, procedural glowing XP orbs, and mob rendering (render/mobs.rs).
- **Procedural Worldgen:** Multi-biome terrain with oceans, trenches, mountains, 3D cave networks, ravines, strata/ore veins, and borderless halo-evaluated trees.
- **Survival Gameplay Loop:**
  - Hold-to-mine, block placement, and middle-click pick.
  - Dropped items & XP orbs with pickup magnetism and 36-slot inventory + hotbar stacking.
  - 2x2 hand crafting, 3x3 crafting table recipes, furnace block entities, and smelting definitions.
  - Tool tiers (wood -> diamond), durability, and harvest-level drop rules.
- **Built-In F3 Telemetry Overlay:** Real-time FPS/frame timings, chunk streaming throughput, visible/dirty chunk counts, draw calls, triangle counts, hardware GPU pass timers, and process CPU/RSS usage.

---

## Quick Start

### Prerequisites
- **Rust toolchain** (Edition 2024 / rustc 1.85+)
- **Tested OS:** macOS (Metal). Untested on Windows/Linux (Linux users will need standard Wayland/X11 windowing headers such as libxkbcommon-dev and libwayland-dev).

### Build & Run
Run from the repository root:

    git clone https://github.com
    cd VoxelCraft
    cargo run --release

(For rapid development builds, cargo run uses opt-level = 1 for workspace crates and opt-level = 3 for dependencies.)

---

## Controls

| Key / Input | Action |
| :--- | :--- |
| W A S D | Move |
| Space | Jump / Swim up / Double-tap in Creative to toggle flight |
| Left Shift | Sneak / Descend while flying |
| Left Ctrl | Sprint |
| Left Click | Break / Hold to mine block (or click world to lock cursor) |
| Right Click | Place block / Open Crafting Table or Furnace |
| Middle Click | Pick targeted block (Creative) |
| 1-9 / Scroll | Select hotbar slot (adjusts fly speed in Spectator) |
| E | Open / close Inventory & 2x2 Crafting |
| M | Cycle Game Mode (Survival -> Creative -> Spectator) |
| T / / | Open chat / command prompt |
| F3 | Toggle debug & performance telemetry overlay |
| Esc | Pause menu / Release cursor |

---

## Roadmap

### Shipped Foundations
- [x] Dense chunk world storage, wgpu 3-pass renderer, and frustum culling
- [x] Offline assetgen crate & .rodata ROM (generated_rom.rs, generated_assets.rs, cold_pools.rs)
- [x] Parallel procedural terrain, caves, ravines, ores, and multi-species trees
- [x] Swept-AABB mob/player physics and Survival / Creative / Spectator modes
- [x] Dropped block/item entities, procedural XP orbs, real inventory stacks, and 2x2 / 3x3 crafting
- [x] Furnace block entities & smelting recipes
- [x] Tool tiers (wood -> diamond), durability, and harvest-level drop rules
- [x] Mob rendering pipeline foundation (crates/client/src/render/mobs.rs)

### Next Up
- [ ] Fix open rendering & inventory defects tracked in BUGS.md
- [ ] Survival vitals (fall damage, drowning, hunger, health regeneration, respawn)
- [ ] Pause screen render distance wiring & chat commands (/tp, /gamemode, /give)
- [ ] Greedy meshing optimization for high render distances
- [ ] Mob spawning, combat AI, and weapons/projectiles
- [ ] Water & lava cellular-automata simulation
- [ ] Multi-dimension world state, Nether Fortress progression, Strongholds, and the Ender Dragon

