VoxelCraft Roadmap & Milestones

Scope: Tracks shipped engine foundations and ordered gameplay milestones toward a playable Survival loop and Ender Dragon boss fight. Keep this file separate from AGENTS.md so AI sessions stay focused on current code unless a task here is explicitly requested.

Shipped Foundations (b975bcc → 087e23b)

• [x] Core Engine & Workspace: Multi-crate Rust layout (world, worldgen, server, client), wgpu 3-pass renderer, frustum culling, packed 8-byte vertices, and F3 telemetry (b975bcc – 8478e4c)
• [x] Data-Driven Blocks & Items: JSON registries (assets/blocks.json, assets/items.json), D2Array block/item texture loaders, and 6-way face orientation mapping (d7bb505 – 15628ab)
• [x] Procedural Worldgen: Stateless parallel column generation via Rayon with biomes, caves, ravines, strata, ores, and borderless haloed trees (594b392 – a72539f)
• [x] Physics, Modes & Block Interaction: Unified MobBody swept AABB collision, Survival/Creative/Spectator modes, DDA raycasting, hold-to-mine, block placement, and middle-click pick (98a3c4d – c7964bd)
• [x] UI & Tooling Pipeline: Crosshair, mining bar, hotbar, F3 debug overlay, chat/command prompt, AGENTS.md, and ./dump + ./apply auto-check/commit workflow (7545350 – 066ce97)
• [x] Dropped Items & XP Orbs (Pt. 1 & 2): Server drop physics/pickup pool, 20 TPS client interpolation mirror, instanced 3D block cubes, 2D item quads, and procedural glowing XP billboards (07e5b2b – 087e23b)

Milestone 1: Survival Inventory, Crafting & Tools (Next Up)

• [ ] Real Player Inventory & Pickup Sync: Replace StubPickupReceiver with server-authoritative 36-slot inventory + hotbar stacks; wire DropPickedUp to real slot counts and XP bar progress
• [ ] Interactive E Inventory & 2x2 Crafting: Make inventory slots clickable/draggable, render actual item/block icons in slots, and implement 2x2 hand crafting + crafting.json recipes
• [ ] Crafting Table (3x3) & Furnace Smelting: Add right-click block interaction for crafting_table (3x3 grid) and furnace (ore smelting + fuel timers)
• [ ] Tool Tiers & Block Drop Rules: Add pickaxes, axes, and shovels (wood → stone → iron → diamond) modifying mine_ticks speed and gating ore/stone drops
• [ ] Survival Vitals & Respawn: Wire fall damage, drowning, hunger/food consumption, health regeneration, and death/respawn screen to the existing HUD bars
• [ ] Pause Menu & Commands: Wire Pause screen render distance slider to ClientToServer::UpdatePlayerChunk and fog_end; hook /tp, /gamemode, and /give in chat

Milestone 2: Engine Performance & Polish

• [ ] Greedy Meshing: Merge coplanar opaque voxel faces in mesh_chunk to cut triangle counts (~70–85%) and unlock 24–32+ chunk render distances
• [ ] F3 Drop Metrics & Repo Hygiene: Plumb active drop instance count into RenderStats (ui/overlays.rs) and add dump*.txt / temp to .gitignore

Milestone 3: Mobs, Combat & AI

• [ ] Entity Renderer: Hierarchical box/limb instanced renderer in wgpu for passive and hostile mobs
• [ ] Mob Spawning & Basic AI: Build wandering, line-of-sight steering, and melee attacks on MobBody (Pig, Zombie, Skeleton, Enderman)
• [ ] Weapons & Projectiles: Melee hitboxes/cooldowns, Bow + Arrow physics, and thrown Ender Pearls

Milestone 4: Fluids & Nether Progression

• [ ] Water & Lava Simulation: Cellular-automata fluid spreading, bucket pickup/placement, and water + lava obsidian/cobblestone generation
• [ ] Multi-Dimension Server State: Support switching active World instances (Overworld ↔ Nether ↔ End) across ClientToServer / ServerToClient
• [ ] Nether Worldgen & Fortress: Netherrack/lava-sea terrain, deterministic macro-region Nether Fortress structure (StructureStart), and Blaze spawners/AI dropping Blaze Rods

Milestone 5: Stronghold & The End (Beatable Loop)

• [ ] Eyes of Ender & Stronghold: Craft Eyes of Ender, float toward deterministic Stronghold coordinates, generate Stronghold rooms + End Portal frame, and light with 12 Eyes
• [ ] The End & Ender Dragon Boss Fight: Central End island, obsidian pillars with healing End Crystals, Ender Dragon state machine (circling, strafing, perching, breath attack), and exit portal victory trigger