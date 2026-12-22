# Development roadmap

Status labels: **Done**, **In progress**, **Planned**, **Blocked**. A feature is not Done until implementation and a repeatable test exist.

## Phase 0 — Source and repository foundation

- [x] Create the public radinBLENDER repository.
- [x] Pin the official RUSTUDIO source as a Git submodule.
- [x] Record upstream revision and GPL-3.0-only attribution.
- [x] Add an independent project-owned mesh/scene core crate.
- [x] Verify recursive submodule checkout and the original core test workflow.

## Phase 1 — Reproducible RUSTUDIO baseline

- [x] Audit the upstream app tabs, mobile workspace, viewport, editable mesh, renderer, animation editor, and Android packaging entry points.
- [ ] Build upstream desktop and Android targets from the pinned revision.
- [ ] Record the upstream Android package ID, app label, signing and build outputs.
- [ ] Capture baseline screenshots and touch interaction tests.
- [x] Add a reproducible integration script that mounts the new workspace as a dock tab and sets the dedicated Android package ID.
- [ ] Pass CI compilation of the integrated upstream app shell (integration script now applies cleanly; compile job is running).

## Phase 2 — Blender workspace MVP

- [x] Add a project-owned polygon mesh and scene model.
- [x] Add an egui workspace prototype with scene hierarchy, cube creation/deletion, numeric transforms, and face extrusion commands.
- [x] Add a lightweight projected 3D preview with orbit and zoom input.
- [ ] Verify the latest editor prototype commit with a passing CI run.
- [ ] Replace the lightweight preview with RUSTUDIO's actual wgpu viewport/render path.
- [x] Add the Blender workspace as a dock tab in the integration patch (pending integrated app-shell compile verification).
- [ ] Add object/vertex/edge/face selection and robust mesh editing.
- [x] Add a versioned JSON project container and validate meshes/transforms on load.
- [x] Expose save/load methods from the editor workspace and test round-trip behavior.
- [ ] Add undo/redo and native file save/open UI (Android Storage Access Framework).

## Phase 3 — Modeling and asset pipeline

- [ ] Vertex/edge/face editing and topology tools.
- [ ] Modifiers, sculpting and UV editor.
- [ ] Materials, texture maps, lighting and cameras.
- [ ] Import/export adapters with round-trip tests.

## Phase 4 — Animation and advanced tools

- [ ] Reuse or adapt RUSTUDIO's animation editor where appropriate.
- [ ] Add general-purpose armatures, weights and rigging.
- [ ] Timeline, keyframes and animation curves.
- [ ] Physics and rendering workflows.
- [ ] Android performance profiles and large-scene tests.

## Phase 5 — Roblox workflow integration

- [ ] Keep RUSTUDIO's Roblox editor available as its own workspace.
- [ ] Add validated transfer of supported meshes/materials/rigs to Roblox assets.
- [ ] Test import/export in a real Roblox-compatible place.
- [ ] Document format limitations instead of silently dropping unsupported data.

## Phase 6 — Release readiness

- [ ] Accessibility, localization, and touch usability review.
- [ ] Crash recovery, project backup and migration tests.
- [ ] License notices and corresponding source in release packages.
- [ ] Signed Android APK build and install/launch verification.

## Deferred

External MCP/ChatGPT connector work starts only after the standalone app and its scene commands are stable.
