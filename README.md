# radinBLENDER

**A mobile-first 3D creation studio with its own radinBLENDER identity, custom modeling workspace, and a separate Roblox editing workspace.**

> **Current status:** source foundation and editor prototype. The official RUSTUDIO source is pinned as a Git submodule. The project-owned crates include an editable polygon-mesh scene model and an egui workspace prototype with a projected 3D preview, orbit/zoom controls, scene hierarchy, numeric transforms, face/edge/vertex editing, and undo/redo. The pinned RUSTUDIO app shell now compiles with the Blender Studio dock tab and native Android document-picker routing; both project-owned tests and integrated app-shell compile passed in CI. The Android APK workflow is prepared but has not yet been run, and no device installation test has been completed. The lightweight preview is still not the final wgpu renderer, and this is not yet a finished Android app or a Blender replacement.

## Product identity and interface

- Android display name and application ID: `radinBLENDER` / `com.radinblender.studio`.
- The Blender workspace opens first and uses a project-owned dark graphite, teal, and amber interface with a custom geometric RB icon.
- Roblox editing remains available as a separate workspace; upstream Java/JNI class names are retained internally where required for Android compatibility, not shown as the app name.
- The current Android lifecycle/render host still comes from the pinned upstream RUSTUDIO codebase. This is a technical foundation, not a claim that the standalone shell has already been replaced. A fully independent application shell remains a separate milestone.

## Source foundation

The application foundation is the official [RUSTUDIO repository](https://github.com/rustudio-org/rustudio), maintained separately by its original authors. We keep it intact as a submodule at `upstream/rustudio` and pin a known commit so builds are reproducible.

Clone with the source included:

```bash
git clone --recurse-submodules https://github.com/radiin1992-code/radinBLENDER.git
cd radinBLENDER
```

If you already cloned without submodules:

```bash
git submodule update --init --recursive
```

See [UPSTREAM.md](UPSTREAM.md) for the exact revision and license notes.

## Planned workspaces

- **Blender Studio:** general-purpose 3D scene creation — mesh/object editing, transforms, sculpting, UVs, materials, rigging, animation, lighting, rendering, and import/export.
- **Roblox Studio:** retain the RUSTUDIO Roblox place editor, Explorer/Properties, Luau, play testing, Roblox assets, and Roblox-specific import/export.
- **Shared foundation:** scene/asset interchange, project files, undo/redo, touch-first viewport controls, and a consistent mobile UI.

## Implemented prototype scope

- `radinblender-core`: polygon mesh data, cube/plane/cylinder/UV-sphere primitives, transform math, validated vertex editing, face extrusion, scene/object management, and versioned JSON project serialization with mesh, transform, object-ID, and ID-allocation validation on load.
- `radinblender-editor`: egui workspace panels for scene hierarchy, object properties, numeric transforms, cube/plane/cylinder/UV-sphere creation, editable vertex and edge operations, face extrusion/inset/deletion, selection modes, projected vertex handles, orbit/zoom, and undo/redo. The Project JSON transfer panel remains available for diagnostics and manual interchange. Native `.radin3d` Open Project / Save Project actions are routed through RUSTUDIO's asynchronous native file-dialog layer; Android uses the upstream Android document-picker bridge. This still needs an Android APK and real-device validation before being called device-tested.
- **Integration verification:** `tools/apply-rustudio-integration.py` registers the Blender workspace as a dock tab beside the Roblox viewport, adds native project-file dialog purposes and handlers, and changes the Android package identity to `com.radinblender.studio`. CI compiles the patched upstream app shell. The preview uses egui painter geometry, not RUSTUDIO's wgpu scene renderer. Android APK packaging and device testing remain pending.

The Blender workspace is intended to become a real modeling workflow, not a decorative screen or a collection of non-functional buttons. Features will be marked complete only after implementation and tests.

## Development

Run the project-owned workspace tests from the repository root:

```bash
cargo test --workspace
```

The upstream Android build instructions and required SDK/NDK/JDK versions are documented in the upstream [README](https://github.com/rustudio-org/rustudio#build-from-source). Android packaging is the next verification step; the workflow refreshes Cargo's lockfile for the added local editor crate before building, because the upstream lockfile does not contain this project-owned workspace member.

## Licensing and attribution

RUSTUDIO is licensed under **GPL-3.0-only**. This project is a derivative distribution and its combined application work must remain compatible with that license. Keep upstream copyright/license notices and clearly mark modifications. The complete upstream license is in `upstream/rustudio/LICENSE` after submodule initialization; the license text is also available at https://www.gnu.org/licenses/gpl-3.0.txt.

RUSTUDIO is independent of Roblox Corporation and is not endorsed by Roblox.

## Online Three.js + MCP implementation

The browser-based implementation is being developed on the `web-threejs-mcp-foundation` branch. It uses HTML and Three.js for the live 3D editor, with the official split MCP TypeScript SDK v2, the 2026-07-28 protocol revision, a stateless compatibility path for 2025-era clients, and a WebSocket bridge into the open scene. It does not require Blender to be installed. See [WEB_STUDIO.md](WEB_STUDIO.md) for setup, deployment, available tools, and current limitations. This web implementation is a separate development track; it has not yet replaced the existing Android/RUSTUDIO build.


The web MCP toolset has expanded to batch and custom mesh creation, transforms/materials, mirroring and arrays, animation, particle VFX, camera cutscenes, model validation, and OBJ/RBXMX/Luau export. See [WEB_STUDIO.md](WEB_STUDIO.md) and [SUPABASE_ARCHITECTURE.md](SUPABASE_ARCHITECTURE.md) for current scope and the deployed Supabase cloud project/version layer.
