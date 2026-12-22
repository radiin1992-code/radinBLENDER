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
LAYOUT_STORE = UPSTREAM / "src" / "layout_store.rs"
PANELS = UPSTREAM / "src" / "panels.rs"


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
    if not CARGO.is_file() or not APP.is_file() or not MANIFEST.is_file() or not LAYOUT_STORE.is_file() or not PANELS.is_file():
        print("RUSTUDIO submodule is missing. Run: git submodule update --init --recursive", file=sys.stderr)
        return 2

    cargo = CARGO.read_text(encoding="utf-8")
    app = APP.read_text(encoding="utf-8")
    manifest = MANIFEST.read_text(encoding="utf-8")
    layout_store = LAYOUT_STORE.read_text(encoding="utf-8")
    panels = PANELS.read_text(encoding="utf-8")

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

    layout_store = replace_once(
        layout_store,
        '    Addon(String),\n}',
        '    Addon(String),\n    BlenderStudio,\n}',
        "saved Blender tab variant",
    )
    layout_store = replace_once(
        layout_store,
        '            Tab::Addon(id) => SavedTab::Addon((*id).to_string()),\n',
        '            Tab::Addon(id) => SavedTab::Addon((*id).to_string()),\n            Tab::Blender => SavedTab::BlenderStudio,\n',
        "serialize Blender tab",
    )
    layout_store = replace_once(
        layout_store,
        '            SavedTab::Addon(id) => Tab::Addon(crate::addons::intern_panel_id(id)),\n',
        '            SavedTab::Addon(id) => Tab::Addon(crate::addons::intern_panel_id(id)),\n            SavedTab::BlenderStudio => Tab::Blender,\n',
        "restore Blender tab",
    )
    panels = replace_once(
        panels,
        '            Tab::Addon(id) => crate::addons::intern_panel_tab_key(id),\n',
        '            Tab::Addon(id) => crate::addons::intern_panel_tab_key(id),\n            Tab::Blender => "radinblender_studio",\n',
        "stable Blender panel key",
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
    LAYOUT_STORE.write_text(layout_store, encoding="utf-8")
    PANELS.write_text(panels, encoding="utf-8")
    print("Applied Blender tab, persistent layout identity, Android package identity, and app-shell integration.")
    print("The Blender workspace is available as a dock tab beside the Roblox viewport.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
