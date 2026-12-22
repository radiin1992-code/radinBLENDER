# Development roadmap

Status labels: **Done**, **In progress**, **Planned**, **Blocked**. A feature is not Done until implementation and a repeatable test exist.

## Phase 0 — Source and repository foundation

- [x] Create the public radinBLENDER repository.
- [x] Pin the official RUSTUDIO source as a Git submodule.
- [x] Record upstream revision and GPL-3.0-only attribution.
- [x] Add an independent project-owned mesh/scene core crate.
- [x] Verify submodule checkout and run core tests in CI (GitHub Actions run #1 passed).

## Phase 1 — Reproducible RUSTUDIO baseline

- [x] Audit the pinned source entry points for app tabs, viewport, renderer, mesh import, document model, and Android packaging.
- [ ] Build upstream desktop and Android targets from the pinned revision.
- [ ] Record current Android package ID, app label, signing and build outputs.
- [ ] Capture baseline screenshots and touch interaction tests.
- [ ] Identify the smallest safe integration points for a workspace switcher.

## Phase 2 — Blender workspace MVP

- [x] Add the first egui workspace panel scaffold with scene hierarchy, cube creation/deletion, numeric transforms, and face extrusion commands (automated tests added; CI verification pending).
- [ ] Mount the Blender workspace as a real tab/workspace in the RUSTUDIO application shell.
- [ ] Add a real 3D viewport workspace using the shared renderer.
- [ ] Connect move/rotate/scale gizmos to project-owned scene commands.
- [ ] Add object/vertex/edge/face selection and validated mesh editing.
- [ ] Add undo/redo and save/load for a native project format.

## Phase 3 — Modeling and asset pipeline

- [ ] Vertex/edge/face editing and topology tools.
- [ ] Modifiers, sculpting and UV editor.
- [ ] Materials, texture maps, lighting and cameras.
- [ ] Import/export adapters with round-trip tests.

## Phase 4 — Animation and advanced tools

- [ ] Armatures, weights and rigging.
- [ ] Timeline, keyframes and animation curves.
- [ ] Physics and rendering workflows.
- [ ] Android performance profiles and large-scene tests.

## Phase 5 — Roblox workflow integration

- [ ] Keep RUSTUDIO's Roblox editor available as its own workspace.
- [ ] Add validated transfer of supported meshes/materials/rigs to Roblox assets.
- [ ] Test import/export in a real Roblox-compatible place.
- [ ] Document format limitations instead of silently dropping unsupported data.

## Phase 6 — Release readiness

- [ ] Accessibility, localization and touch usability review.
- [ ] Crash recovery, project backup and migration tests.
- [ ] License notices and corresponding source in release packages.
- [ ] Signed Android APK build and install/launch verification.

## Deferred

External MCP/ChatGPT connector work starts only after the standalone app and its scene commands are stable.
