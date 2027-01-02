# VoxelCraft Workflow, Directives & Context Snapshot

Purpose: Living reference prepended by ./dump so every new session or partial dump stays grounded in the exact rules, conventions, and non-obvious guards of the codebase. See README.md for project status/roadmap and BUGS.md for open defects.

## 1. Core Collaboration Rules (The Deal)

1. Never guess unseen files or signatures. Before writing code that touches a module, enum, struct, or crate boundary not already in the current session, stop and emit a NEED block.
2. Use surgical PATCH blocks for existing files. Scope each SEARCH block to a complete logical unit (a full function, struct/enum, impl method, or complete match arm) so file.count(search) == 1 is guaranteed.
3. Use FILE for brand-new files, and MKDIR / DELETE for directory/file ops. Do not emit throwaway helper scripts (like .py migration scripts) unless explicitly requested.
4. Always include a trailing newline at the end of every emitted file/patch block.
5. Fast feedback loop: cargo run and cargo check --workspace are fast on this machine; paste compiler error blocks verbatim when anything fails.
6. Mandatory Conventional Commit Block: Every single response containing PATCH, FILE, MKDIR, or DELETE MUST end with a COMMIT block (1-line summary <= 72 chars + 2-4 concise bullets) so ./apply auto-commits once cargo check passes.
7. Single Outer 4-Backtick Code Block (CRITICAL): Wrap your entire protocol response (NEED or PATCH/FILE/COMMIT) inside ONE single outer 4-backtick code block and NEVER use triple backticks inside doc comments (///) or code—this keeps the entire payload inside one unbroken copyable box in the UI and prevents generics from being HTML-sanitized.
8. Immediate Execution on dump.txt Upload: When the user pastes or uploads dump.txt / dumpOne.txt (even with minimal or no accompanying text), treat that immediately as the command to generate the staged task from the preceding turn.

## 2. Commenting Directives (Future-You Protection)

When writing or patching code, add explicit inline comments for anything that might later look redundant, premature, or tempting to prune during an optimization pass:
- // WHY: — Explains a non-obvious guard, ordering constraint, or edge case (e.g., why mouse capture clicks must be consumed before reaching BlockInteractor, or why Spectator clamps scroll instead of wrapping).
- // KEEP: — Marks code/fields/hooks that look unused or over-built today but are intentionally preserved for upcoming systems (e.g., world_face_to_local for directional blocks, VoxelSample::Unloaded vs. Loaded(BLOCK_AIR)).
- // WIP: — Clearly labels temporary stubs or UI-only previews (e.g., Pause screen render distance slider if not yet wired to streaming).
- Public API / boundary docs: Brief /// doc comments on cross-crate structs, enums, and protocol messages (ClientToServer, ServerToClient). Never put triple backticks inside /// comments.

## 3. Two-Way Clipboard Protocol

### Requesting Context (NEED)
Wrap the request in a single outer 4-backtick block:
    === NEED ===
    crates/client/src/ui/mod.rs
    crates/client/src/render/mod.rs
    === END_NEED ===
Click the code block's Copy icon and run ./dump --clip (auto-copies dumpOne.txt back to your clipboard when single-chunk).

### Patching, Creating, Moving, Deleting & Committing (Single 4-Backtick Block)
Wrap all file operations and the mandatory COMMIT block inside one outer 4-backtick block:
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
./apply aborts loudly if any SEARCH block matches 0 times or more than 1 time, runs cargo check --workspace --all-targets, and commits with COMMIT only if the build passes.

## 4. Current Repo Snapshot (5 Crates, 67 Files, ~23.8k LOC)

- crates/assetgen/ — Offline generator emitting checked-in .rs ROM and asset tables:
  - lib.rs, main.rs, canvas.rs
  - blocks_natural.rs, blocks_wood_crops.rs, blocks_workstations.rs
  - items_food_tools.rs, items_materials.rs
- crates/world/ — Core data, physics, registries, and gameplay logic:
  - lib.rs, rom.rs, generated_rom.rs, cold_pools.rs, blocks.rs, items.rs, drops.rs, mob.rs
  - defs/ — mod.rs, recipes.rs, smelting.rs, tags.rs (definitions live in Rust, not runtime JSON)
  - inventory/ — mod.rs, actions.rs, stack.rs, tests.rs
  - container/ — mod.rs, furnace.rs, transfer.rs, tests.rs
  - crafting/ — mod.rs, recipes.rs, smelting.rs, tests.rs
- crates/worldgen/ — Parallel column generation via rayon:
  - lib.rs, noise.rs, terrain.rs, trees.rs
- crates/server/ — Dedicated authoritative voxel-server thread:
  - lib.rs, containers.rs, protocol.rs
- crates/client/ — wgpu renderer, input, telemetry, and egui UI:
  - main.rs, interaction.rs, player.rs, telemetry.rs
  - render/ — mod.rs, pipelines.rs, mesh.rs, textures.rs, camera.rs, shader.wgsl, generated_assets.rs, drops.rs, mobs.rs
  - ui/ — mod.rs, hud.rs, inventory_screen.rs, containers.rs, debug_overlay.rs, chat.rs, pause.rs, icons.rs, overlays.rs

## 5. Known Non-Obvious Gotchas & Decisions

- Strict crate boundaries: crates/server handles simulation, physics, containers, and protocol sync only—never put world-generation or debug-tower logic inside server (belongs strictly in crates/worldgen).
- winit::event::WindowEvent::ScaleFactorChanged { .. } is a struct variant (do not match with (_)).
- Capture click on an unfocused window returns InputTarget::Ui so regaining mouse lock never breaks/places a block.
- ./dump prepends the directive header below so it automatically travels with every clipboard context dump.

## 6. Reference dump & apply Directive Header

    === DIRECTIVES ===
    - Wrap your ENTIRE response payload inside ONE single outer 4-backtick code block and NEVER use triple backticks inside doc comments or code.
    - You MUST ask for missing files via NEED blocks before patching unseen code.
    - Use PATCH blocks with SEARCH / REPLACE / END_SEARCH / END_PATCH scoped to full functions/structs/arms (exact unique match).
    - Use FILE blocks for brand-new files, plus optional MKDIR and DELETE. No throwaway helper scripts.
    - Add // WHY: comments for non-obvious guards, // KEEP: for intentionally preserved hooks/future-facing code, and // WIP: for temporary stubs.
    - Never prune code marked // KEEP: without explicit confirmation.
    - MANDATORY: End every patch/file response with a COMMIT block (1-line summary <= 72 chars + 2-4 bullets) for ./apply.
    === END_DIRECTIVES ===

