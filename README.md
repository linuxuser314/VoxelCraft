# VoxelCraft

A fast, data-driven 3D voxel sandbox and survival engine written in Rust on top of `wgpu`, `winit`, and `egui`.

> **Current Status:** Active early prototype (~12.6k lines of Rust). Core world generation, multi-pass `wgpu` rendering, swept-AABB physics, `Survival`/`Creative`/`Spectator` modes, dropped item & XP orb entities, inventory management, and 2x2 / 3x3 crafting are playable. Furnace smelting, tool tiers, mobs, and Nether/End progression are in active development.
>
> **Platform Note:** Currently developed and tested exclusively on **macOS** (Apple Silicon / Metal). Windows (DX12/Vulkan) and Linux (Vulkan/Wayland/X11) should compile via `wgpu`, though they are not yet tested.

---

## Features

* **Multi-Crate Engine Architecture:** Clean separation across `world` (dense contiguous chunk storage, registries, physics), `worldgen` (stateless parallel terrain & biome generation via `rayon`), `server` (authoritative background simulation thread), and `client` (`wgpu` renderer & `egui` UI).
* **Custom `wgpu` Voxel & Entity Pipeline:**
  * 8-byte bit-packed voxel vertices with frustum culling, distance fog, and mipmapped `D2Array` block/item textures.
  * Separate opaque, alpha-tested cutout, and back-to-front translucent render passes.
  * GPU-instanced dropped 3D block cubes, 2D item sprites, and procedural glowing XP orbs with smooth 20 TPS client interpolation.
* **Procedural Worldgen:** Multi-biome terrain with oceans, trenches, mountains, 3D cave networks, ravines, strata/ore veins, and borderless halo-evaluated trees (oak, birch, 1x1 & 2x2 spruce).
* **Survival Gameplay Loop:**
  * Hold-to-mine with block hardness (`assets/blocks.json`), block placement, and middle-click pick.
  * Dropped items & XP orbs with pickup magnetism and 36-slot inventory + hotbar stacking.
  * 2x2 hand crafting and 3x3 crafting table recipes (including mixed-wood plank recipes).
* **Built-In `F3` Telemetry Overlay:** Real-time FPS/frame timings, chunk streaming throughput, visible/dirty chunk counts, draw calls, triangle counts, hardware GPU pass timers, and process CPU/RSS usage.

---

## Quick Start

### Prerequisites
* **Rust toolchain** (Edition 2024 / `rustc` 1.85+)
* **Tested OS:** macOS (Metal). Untested on Windows/Linux (Linux users will need standard Wayland/X11 windowing headers such as `libxkbcommon-dev` and `libwayland-dev`).

### Build & Run
Run from the repository root so the client can locate the `assets/` directory:

    git clone https://github.com
    cd VoxelCraft
    cargo run --release

*(For rapid development builds, `cargo run` uses `opt-level = 1` for workspace crates and `opt-level = 3` for dependencies.)*

---

## Controls

| Key / Input | Action |
| :--- | :--- |
| **`W` `A` `S` `D`** | Move |
| **`Space`** | Jump / Swim up / Double-tap in Creative to toggle flight |
| **`Left Shift`** | Sneak / Descend while flying |
| **`Left Ctrl`** | Sprint |
| **`Left Click`** | Break / Hold to mine block (or click world to lock cursor) |
| **`Right Click`** | Place block / Open Crafting Table |
| **`Middle Click`** | Pick targeted block (Creative) |
| **`1`–`9` / Scroll** | Select hotbar slot (adjusts fly speed in Spectator) |
| **`E`** | Open / close Inventory & 2x2 Crafting |
| **`M`** | Cycle Game Mode (`Survival` → `Creative` → `Spectator`) |
| **`T` / `/`** | Open chat / command prompt |
| **`F3`** | Toggle debug & performance telemetry overlay |
| **`Esc`** | Pause menu / Release cursor |

---

## Roadmap

- [x] Dense chunk world storage, `wgpu` 3-pass renderer, and frustum culling
- [x] Parallel procedural terrain, caves, ravines, ores, and multi-species trees
- [x] Swept-AABB mob/player physics and `Survival` / `Creative` / `Spectator` modes
- [x] Dropped block/item entities, procedural XP orbs, real inventory stacks, and 2x2 / 3x3 crafting
- [ ] Furnace block entities & smelting recipes
- [ ] Tool tiers (`wood` → `diamond`), durability, and harvest-level drop rules
- [ ] Survival vitals (fall damage, drowning, hunger, health regeneration, respawn)
- [ ] Greedy meshing optimization for high render distances
- [ ] Mobs & combat AI, Nether Fortress progression, Strongholds, and the Ender Dragon
