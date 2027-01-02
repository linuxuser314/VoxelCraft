# VoxelCraft Known Bugs & Issues

Tracks confirmed rendering, physics, and UI defects against the current workspace (`assetgen` + `.rodata` ROM + `world` / `worldgen` / `server` / `client`). Move fixed items out or remove them once verified in-game.

---

## Rendering & Meshing

- [ ] **Water ribbons in caves** — Water generates/renders as stray ribbon artifacts inside cave systems (see screenshot).
- [ ] **Water surface disappears underwater** — Going underwater hides the underside of the water surface from view (back-face culling / translucent pass handling).
- [ ] **Glass interior & opposing face culling** — Glass blocks cull interior faces and the opposing side from visibility instead of rendering properly as translucent/cutout neighbors.
- [ ] **Air-inside-water visual glitch** — When an air block exists inside a water volume (fluids do not flow yet, which is expected), looking through it glitches visually because you are inside a non-solid block volume surrounded by water faces.
- [ ] **Dropped block item entities reuse one texture on all sides** — 3D dropped block entities apply the same texture to every face instead of per-face tiles (causing a broken grass block appearance).

## Inventory, Crafting & UI

- [ ] **Creative inventory not visible** — Opening inventory in Creative mode does not display the creative item catalog/panel.
- [ ] **Survival spawns with 9 pre-filled hotbar stacks** — New Survival sessions still auto-populate the hotbar with 9 starter stacks instead of starting clean.
- [ ] **No partial-stack splitting in crafting grid** — The Survival crafting UI does not support splitting a stack across multiple slots (e.g., forcing four separate grab-craft cycles to turn logs into planks for a crafting table).

