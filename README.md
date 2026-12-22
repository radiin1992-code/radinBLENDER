# radinBLENDER

**A mobile-first 3D creation studio built on the RUSTUDIO Rust application, with a dedicated Blender-style modeling workspace and a Roblox workflow.**

> **Project status:** foundation phase. The upstream RUSTUDIO source is pinned as a Git submodule; the first project-owned crate implements the initial editable mesh/scene data model. This repository does **not** yet claim to be a complete Blender replacement or a finished Android app.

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

The Blender workspace is intended to be a real modeling workflow, not a decorative screen or a collection of non-functional buttons. Features will be marked complete only after implementation and tests.

## Development

The project-owned core crate currently has no third-party dependencies:

```bash
cargo test --workspace
```

The upstream Android build instructions and required SDK/NDK/JDK versions are documented in the upstream [README](https://github.com/rustudio-org/rustudio#build-from-source). Android packaging and app identity changes will be handled after the source integration is in place.

## Licensing and attribution

RUSTUDIO is licensed under **GPL-3.0-only**. This project is a derivative distribution and its combined application work must remain compatible with that license. Keep upstream copyright/license notices and clearly mark modifications. The complete upstream license is in `upstream/rustudio/LICENSE` after submodule initialization; the license text is also available at https://www.gnu.org/licenses/gpl-3.0.txt.

RUSTUDIO is independent of Roblox Corporation and is not endorsed by Roblox.
