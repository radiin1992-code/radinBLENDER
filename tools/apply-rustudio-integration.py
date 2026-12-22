#!/usr/bin/env python3
"""Apply the radinBLENDER workspace integration to the pinned RUSTUDIO submodule.

The upstream checkout remains a clean, separately licensed Git submodule in the
repository. This script applies a small, reproducible working-tree patch so the
Blender workspace can be compiled into the RUSTUDIO app shell.
"""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
UPSTREAM = ROOT / "upstream" / "rustudio"
CARGO = UPSTREAM / "Cargo.toml"
APP = UPSTREAM / "src" / "app.rs"
MANIFEST = UPSTREAM / "tools" / "android" / "AndroidManifest.xml"


def replace_once(source: str, old: str, new: str, label: str) -> str:
    if new in source:
        return source
    count = source.count(old)
    if count != 1:
        raise RuntimeError(f"Expected exactly one anchor for {label}; found {count}. Upstream revision may have changed.")
    return source.replace(old, new, 1)


def replace_all(source: str, old: str, new: str, label: str) -> str:
    if new in source and old not in source:
        return source
    count = source.count(old)
    if count == 0:
        raise RuntimeError(f"Missing anchor for {label}. Upstream revision may have changed.")
    return source.replace(old, new)


def main() -> int:
    if not CARGO.is_file() or not APP.is_file() or not MANIFEST.is_file():
        print("RUSTUDIO submodule is missing. Run: git submodule update --init --recursive", file=sys.stderr)
        return 2

    cargo = CARGO.read_text(encoding="utf-8")
    app = APP.read_text(encoding="utf-8")
    manifest = MANIFEST.read_text(encoding="utf-8")

    cargo = replace_once(
        cargo,
        'rustudio-core = { path = "crates/rustudio-core" }\n',
        'rustudio-core = { path = "crates/rustudio-core" }\n'
        'radinblender-editor = { path = "../../crates/radinblender-editor" }\n',
        "RUSTUDIO editor dependency",
    )

    app = replace_once(
        app,
        'use egui::RichText;\n',
        'use egui::RichText;\nuse radinblender_editor::BlenderWorkspace;\n',
        "BlenderWorkspace import",
    )
    app = replace_once(
        app,
        'pub enum Tab {\n    Viewport,\n',
        'pub enum Tab {\n    Viewport,\n    /// General-purpose 3D modeling workspace supplied by radinBLENDER.\n    Blender,\n',
        "Blender dock tab",
    )
    app = replace_once(
        app,
        '            Tab::Viewport => "Viewport",\n',
        '            Tab::Viewport => "Viewport",\n            Tab::Blender => "Blender Studio",\n',
        "Blender tab title",
    )
    app = replace_once(
        app,
        '    let mut dock = DockState::new(vec![Tab::Viewport]);\n',
        '    let mut dock = DockState::new(vec![Tab::Viewport, Tab::Blender]);\n',
        "default dock layout",
    )
    app = replace_once(
        app,
        '            Tab::Viewport => {\n                self.ed.ui.play_server_drawn = true;\n',
        '            Tab::Blender => {\n'
        '                let context = ui.ctx().clone();\n'
        '                let state_id = egui::Id::new("radinblender.blender_workspace");\n'
        '                let mut workspace = context.data(|data| data.get_temp::<BlenderWorkspace>(state_id))\n'
        '                    .unwrap_or_default();\n'
        '                workspace.show(ui);\n'
        '                context.data_mut(|data| data.insert_temp(state_id, workspace));\n'
        '            }\n'
        '            Tab::Viewport => {\n                self.ed.ui.play_server_drawn = true;\n',
        "Blender workspace tab renderer",
    )

    manifest = replace_once(
        manifest,
        'package="io.github.rippelz.rustudio"',
        'package="com.radinblender.studio"',
        "Android application package id",
    )
    manifest = replace_all(
        manifest,
        'android:label="Rustudio"',
        'android:label="radinBLENDER"',
        "Android application label",
    )
    manifest = replace_once(
        manifest,
        'android:authorities="io.github.rippelz.rustudio.documents"',
        'android:authorities="com.radinblender.studio.documents"',
        "Android documents provider authority",
    )

    CARGO.write_text(cargo, encoding="utf-8")
    APP.write_text(app, encoding="utf-8")
    MANIFEST.write_text(manifest, encoding="utf-8")
    print("Applied radinBLENDER integration and Android app identity to the RUSTUDIO working tree.")
    print("The Blender workspace is available as a dock tab beside the Roblox viewport.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
