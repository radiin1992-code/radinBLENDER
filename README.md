# radinBLENDER

**A mobile-first 3D creation studio built on the RUSTUDIO Rust application, with a dedicated Blender-style modeling workspace and a Roblox workflow.**

> **Current status:** source foundation and editor prototype. The official RUSTUDIO source is pinned as a Git submodule. The project-owned crates now include an editable polygon-mesh scene model and an egui workspace prototype with a projected 3D preview, orbit/zoom controls, scene hierarchy, numeric transforms, and face extrusion. The prototype is not yet mounted in the RUSTUDIO app shell, and its preview is not the final wgpu renderer. This is not yet a finished Android app or a Blender replacement.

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

- `radinblender-core`: polygon mesh data, cube primitive, transform math, mesh validation, face extrusion, scene/object management, and versioned JSON project serialization with validation on load.
- `radinblender-editor`: egui workspace panels for scene hierarchy, object properties, numeric transforms, cube creation/deletion, and face extrusion. Its lightweight preview projects mesh faces into the viewport and supports orbit and zoom gestures. The workspace exposes validated project JSON save/load methods; the native file-picker/Android SAF UI is still pending.
- **Still not integrated:** the editor crate is not yet registered as a RUSTUDIO dock tab. The preview uses egui painter geometry, not RUSTUDIO's wgpu scene renderer. No Android APK has been produced from this repository yet.

The Blender workspace is intended to become a real modeling workflow, not a decorative screen or a collection of non-functional buttons. Features will be marked complete only after implementation and tests.

## Development

Run the project-owned workspace tests from the repository root:

```bash
cargo test --workspace
```

The upstream Android build instructions and required SDK/NDK/JDK versions are documented in the upstream [README](https://github.com/rustudio-org/rustudio#build-from-source). Android packaging and app identity changes will be handled after app-shell integration and a reproducible baseline build.

## Licensing and attribution

RUSTUDIO is licensed under **GPL-3.0-only**. This project is a derivative distribution and its combined application work must remain compatible with that license. Keep upstream copyright/license notices and clearly mark modifications. The complete upstream license is in `upstream/rustudio/LICENSE` after submodule initialization; the license text is also available at https://www.gnu.org/licenses/gpl-3.0.txt.

RUSTUDIO is independent of Roblox Corporation and is not endorsed by Roblox.
