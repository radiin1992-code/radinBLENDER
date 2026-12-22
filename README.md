# radinBLENDER

**A mobile-first 3D creation studio built on the RUSTUDIO Rust application, with a dedicated Blender-style modeling workspace and a Roblox workflow.**

> **Project status:** foundation and editor-scaffold phase. The upstream RUSTUDIO source is pinned as a Git submodule. Project-owned crates provide an editable polygon mesh/scene model and the first interactive egui workspace panels. The panels are not yet connected to the RUSTUDIO app shell or its 3D renderer; this is not yet a finished Android app or a Blender replacement.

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

## Workspaces

- **Blender Studio:** general-purpose 3D scene creation — mesh/object editing, transforms, sculpting, UVs, materials, rigging, animation, lighting, rendering, and import/export.
- **Roblox Studio:** retain the RUSTUDIO Roblox place editor, Explorer/Properties, Luau, play testing, Roblox assets, and Roblox-specific import/export.
- **Shared foundation:** scene/asset interchange, project files, undo/redo, touch-first viewport controls, and a consistent mobile UI.

## Current implementation

- `radinblender-core`: indexed polygon mesh data, cube primitive, transform math, mesh validation, face extrusion, and scene/object management.
- `radinblender-editor`: first interactive egui panels for scene selection, adding/deleting cubes, numeric transforms, and face extrusion. These panels edit the real scene model.
- **Not integrated yet:** the editor panels are not mounted in RUSTUDIO's application tabs, and no new 3D viewport renderer is claimed. The next step is to connect the workspace to RUSTUDIO's existing wgpu viewport safely.

The Blender workspace is intended to be a real modeling workflow, not a decorative screen or a collection of non-functional buttons. Features will be marked complete only after implementation and tests.

## Development

Run the project workspace tests:

```bash
cargo test --workspace
```

The upstream Android build instructions and required SDK/NDK/JDK versions are documented in the upstream [README](https://github.com/rustudio-org/rustudio#build-from-source). Android packaging and app identity changes will be handled after app-shell integration and a reproducible baseline build.

## Licensing and attribution

RUSTUDIO is licensed under **GPL-3.0-only**. This project is a derivative distribution and its combined application work must remain compatible with that license. Keep upstream copyright/license notices and clearly mark modifications. The complete upstream license is in `upstream/rustudio/LICENSE` after submodule initialization; the license text is also available at https://www.gnu.org/licenses/gpl-3.0.txt.

RUSTUDIO is independent of Roblox Corporation and is not endorsed by Roblox.
