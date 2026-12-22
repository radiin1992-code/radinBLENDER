# Architecture

## 1. Upstream application base

The upstream application is kept unchanged at `upstream/rustudio` as a pinned Git submodule. Its Rust + egui + wgpu application, native Android bridge, renderer, Roblox engine/editor, project handling, and existing mobile interaction are the starting point.

Do not copy a second renderer or replace the upstream editor before measuring what can be reused. Do not edit upstream files directly without recording the change as a project-owned patch or a clearly attributed upstream contribution.

## 2. Project-owned modules

- `crates/radinblender-core`: UI-independent mesh, transform, object, and scene data. This is the source of truth for modeling operations.
- Future editor integration: Blender workspace panels and tools hosted by the upstream application.
- Future interchange layer: import/export adapters and shared asset metadata.
- Future Roblox workspace: existing Roblox editing workflow remains available and is not replaced by Blender mode.

## 3. Blender workspace boundaries

The general 3D workspace must eventually provide:
- viewport camera orbit, pan, zoom, perspective/orthographic and standard views;
- object mode and edit mode with vertex/edge/face selection;
- real topology operations (extrude, inset, bevel, loop cut, merge, delete);
- transform gizmos and numeric transform fields;
- modifier stack, sculpting, UV editing, PBR materials and texture maps;
- armatures, skinning, animation timeline and keyframes;
- lights, cameras, render settings, physics, and asset import/export.

These are capabilities to implement and test, not claims about the current foundation crate.

## 4. Android-first constraints

Target touch interaction and memory/thermal limits from the beginning. Keep panels collapsible, provide large touch targets, avoid desktop-only hover interactions, and use the upstream Android build pipeline only after app identity and integration changes are ready.

## 5. Automation boundary

Any future external automation/MCP layer must call the same validated scene commands as the UI. It must not bypass mesh validation, project boundaries, permissions, or undo history. MCP is intentionally deferred until the app works locally.

## 6. Licensing

RUSTUDIO is GPL-3.0-only. Preserve its notices and mark every modification. Project-owned code in this combined derivative is also GPL-3.0-only unless a file states a compatible exception.


## 7. Audited integration points in the pinned RUSTUDIO revision

The initial source audit is against upstream commit `db1f50fe04122b291e009fc3f898bcf535b52cac`:

- `src/app.rs` owns `RustudioApp`, the `Tab` enum, and the `egui_dock` layout. The workspace switch and Blender panels should integrate here; replacing the application shell would throw away working mobile and editor infrastructure.
- `src/viewport.rs` contains the existing Roblox viewport, selection, picking, and transform gizmos. Its Roblox-specific assumptions need a separate modeling interaction layer rather than being silently reused as if it were a general mesh editor.
- `crates/rustudio-render` is the existing wgpu renderer. Reuse its GPU/device and presentation pipeline instead of introducing a second renderer.
- `crates/rustudio-core/src/mesh.rs` currently parses Roblox `.mesh` and OBJ inputs into de-indexed triangle geometry (`MeshData`). It is useful for import/rendering, but it is not an indexed polygon-topology editing model. The project-owned `radinblender-core::Mesh` therefore stores indexed vertices and polygon loops for editable topology.
- `crates/rustudio-core/src/doc.rs` is the Roblox DOM document and its change journal. Blender scenes need their own object/mesh command history; a deliberate bridge can later transfer supported assets into Roblox documents.
- Android starts through `crates/rustudio-android` and `tools/android/build-apk.sh`. Keep that native entry point and change package identity only after the combined app builds.

The first renderer bridge should convert validated editable polygons into triangulated render data. It must preserve the original polygon topology in the project file; render triangles are a derived cache, not the editable source of truth.
