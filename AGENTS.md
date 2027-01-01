VoxelCraft Workflow, Directives & Context Snapshot

Purpose: Living reference prepended by ./dump so every new session or partial dump stays grounded in the exact rules, conventions, and non-obvious guards of the codebase.

1. Core Collaboration Rules (The Deal)

1. Never guess unseen files or signatures. Before writing code that touches a module, enum, struct, or crate boundary not already in the current session, stop and emit a === NEED === block.
2. Use surgical === PATCH: path === blocks for existing files. Scope each === SEARCH === block to a complete logical unit (a full function, struct/enum, impl method, or complete match arm) so file.count(search) == 1 is guaranteed.
3. Use === FILE: path === for brand-new files, and === MKDIR: dir === / === DELETE: path === for directory/file ops. Do not emit throwaway helper scripts (like .py migration scripts) unless explicitly requested.
4. Always include a trailing newline at the end of every emitted file/patch block.
5. Fast feedback loop: cargo run and cargo check --workspace are fast on this machine; paste compiler error blocks verbatim when anything fails.
6. Mandatory Conventional Commit Block: Every single response containing === PATCH ===, === FILE ===, === MKDIR ===, or === DELETE === MUST end with a === COMMIT === ... === END_COMMIT === block (1-line summary <= 72 chars + 2–4 concise bullets) so ./apply auto-commits once cargo check passes.
7. Single Outer 4-Backtick Code Block (CRITICAL): Wrap your entire protocol response (NEED or PATCH/FILE/COMMIT) inside ONE single outer 4-backtick code block (````text ... ````) and NEVER use triple backticks (```) inside doc comments (///) or code—this keeps the entire payload inside one unbroken copyable box in the UI and prevents <T> generics from being HTML-sanitized.
8. Immediate Execution on dump.txt Upload: When the user pastes or uploads dump.txt (even with minimal or no accompanying text), treat that immediately as the command to generate the staged task from the preceding turn.

2. Commenting Directives (Future-You Protection)

When writing or patching code, add explicit inline comments for anything that might later look redundant, premature, or tempting to prune during an optimization pass:
• // WHY: — Explains a non-obvious guard, ordering constraint, or edge case (e.g., why mouse capture clicks must be consumed before reaching BlockInteractor, or why Spectator clamps scroll instead of wrapping).
• // KEEP: — Marks code/fields/hooks that look unused or over-built today but are intentionally preserved for upcoming systems (e.g., world_face_to_local for directional blocks, VoxelSample::Unloaded vs. Loaded(BLOCK_AIR), server-side Aabb checks until authoritative player transforms exist).
• // WIP: — Clearly labels temporary stubs or UI-only previews (e.g., Pause screen render distance slider not yet wired to streaming, dummy Survival health/hunger/XP values).
• Public API / boundary docs: Brief /// doc comments on cross-crate structs, enums, and protocol messages (ClientToServer, ServerToClient). Never put triple backticks inside /// comments.

3. Two-Way Clipboard Protocol


Requesting Context (=== NEED ===)

Wrap the request in a single outer 4-backtick block:
text
=== NEED ===
crates/client/src/ui/mod.rs
crates/client/src/render/mod.rs
=== END_NEED ===
Use code with caution.
Click the code block's Copy icon and run ./dump --clip (auto-copies dump.txt back to your clipboard).

Patching, Creating, Moving, Deleting & Committing (Single 4-Backtick Block)

Wrap all file operations and the mandatory === COMMIT === block inside one outer 4-backtick block:
text
=== MKDIR: assets/textures/items ===

=== PATCH: crates/client/src/ui/mod.rs ===
=== SEARCH ===
<exact existing function / struct / match arm>
=== REPLACE ===
<exact replacement>
=== END_SEARCH ===
=== END_PATCH ===

=== FILE: crates/client/src/some_new_module.rs ===
<full file content>
=== END_FILE ===

=== DELETE: path/to/obsolete_file.rs ===

=== COMMIT ===
type(scope): concise summary

- Key change or architectural reason
- Cross-crate or protocol impact
=== END_COMMIT ===
Use code with caution.
./apply aborts loudly if any SEARCH block matches 0 times or more than 1 time, runs cargo check --workspace --all-targets, and commits with === COMMIT === only if the build passes.

4. Current Repo Snapshot (Update per Milestone)

• Assets (assets/)
	• blocks.json — Block definitions, mine_ticks, render modes, textures, and block drop rules (Item Entities Pt. 1).
	• items.json — Non-block item definitions, textures, and stack limits (Item Entities Pt. 1).
	• Block textures currently live in assets/block-textures/ (check crates/client/src/render/textures.rs before assuming assets/textures/blocks/).
• crates/world/
	• blocks.rs — BlockRegistry loaded from assets/blocks.json, Face, BlockFaceTiles, world_face_to_local, RenderMode, mine_ticks, MINE_TICKS_UNBREAKABLE (u16::MAX).
	• lib.rs — CHUNK_SIZE = 16, WORLD_HEIGHT_CHUNKS = 16, dense World pool (swap_remove), VoxelSample (Loaded/Unloaded), World::set_block.
	• mob.rs — Aabb, GameMode, MobBody, step_mob_body physics/collision helpers.
	• drops.rs / items.rs (Item Entities Pt. 1) — Item registry/pool (DropPool, DroppedEntity, DropSnapshot, DropUpdate, XP orbs) shared across world, server, and client.
• crates/worldgen/ — Parallel column generation via Rayon (generate_columns_parallel, block_at, caves, ravines, haloed trees).
• crates/server/ — Dedicated voxel-server thread; ClientToServer (UpdatePlayerChunk, BreakBlock, PlaceBlock, player position/pickup updates, Shutdown), ServerToClient (ChunkLoaded, ColumnLoaded, ChunkUnloaded, BlockChanged, plus drop spawn/update/despawn/pickup events from Pt. 1). Dependencies: world, worldgen, glam, rustc-hash.
• crates/client/
	• main.rs — App event loop, server sync, BlockChanged → renderer.set_block.
	• interaction.rs — Amanatides & Woo DDA raycast_voxel, BlockInteractor (hold-to-mine in Survival, instant + repeat in Creative, RMB place, MMB pick).
	• player.rs — PlayerController movement, camera sync, mode/hotbar state.
	• render/ — mod.rs (opaque / cutout / translucent / target wireframe outline passes, GPU timestamp timer, set_block + border-neighbor dirtying), camera.rs (Camera, Frustum), mesh.rs (PackedVertex, mesh_chunk), textures.rs.
	• telemetry.rs — DebugMetrics, RenderStats, TelemetryTracker (FPS, chunk rates, CPU/RSS).
	• ui/ — mod.rs (UiOverlay, UiState, input routing), hud.rs (crosshair, mining bar, 9-slot hotbar, Survival bars), overlays.rs (F3 debug, chat/cmd, E inventory mockup, Esc pause mockup).

5. Known Non-Obvious Gotchas & Decisions

• Strict crate boundaries: crates/server handles simulation, physics, and protocol sync only—never put world-generation or debug-tower logic inside server (belongs strictly in crates/worldgen).
• winit::event::WindowEvent::ScaleFactorChanged { .. } is a struct variant (do not match with (_)).
• Capture click on an unfocused window returns InputTarget::Ui so regaining mouse lock never breaks/places a block.
• ./dump prepends the directive header below so it automatically travels with every clipboard context dump.

6. Reference dump & apply Directive Header

text
=== DIRECTIVES ===
- Wrap your ENTIRE response payload inside ONE single outer 4-backtick code block (````text ... ````) and NEVER use triple backticks (```) inside doc comments or code.
- You MUST ask for missing files via === NEED === ... === END_NEED === before patching unseen code.
- Use === PATCH: path === with === SEARCH === ... === REPLACE === ... === END_SEARCH === ... === END_PATCH === scoped to full functions/structs/arms (exact unique match).
- Use === FILE: path === ... === END_FILE === for brand-new files, plus optional === MKDIR: dir === and === DELETE: path ===. No throwaway helper scripts.
- Add // WHY: comments for non-obvious guards, // KEEP: for intentionally preserved hooks/future-facing code, and // WIP: for temporary stubs.
- Never prune code marked // KEEP: without explicit confirmation.
- MANDATORY: End every patch/file response with a === COMMIT === ... === END_COMMIT === block (1-line summary <= 72 chars + 2-4 bullets) for ./apply.
=== END_DIRECTIVES ===
Use code with caution.