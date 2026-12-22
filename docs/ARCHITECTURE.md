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
