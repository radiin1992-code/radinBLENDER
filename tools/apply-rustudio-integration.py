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
FILE_DIALOG = UPSTREAM / "src" / "file_dialog.rs"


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
    if not CARGO.is_file() or not APP.is_file() or not MANIFEST.is_file() or not LAYOUT_STORE.is_file() or not PANELS.is_file() or not FILE_DIALOG.is_file():
        print("RUSTUDIO submodule is missing. Run: git submodule update --init --recursive", file=sys.stderr)
        return 2

    cargo = CARGO.read_text(encoding="utf-8")
    app = APP.read_text(encoding="utf-8")
    manifest = MANIFEST.read_text(encoding="utf-8")
    layout_store = LAYOUT_STORE.read_text(encoding="utf-8")
    panels = PANELS.read_text(encoding="utf-8")
    file_dialog = FILE_DIALOG.read_text(encoding="utf-8")

    file_dialog = replace_once(
        file_dialog,
        '    GeneratorImage,\n}',
        '    GeneratorImage,\n'
        '    /// Open a native radinBLENDER project file.\n'
        '    RadinBlenderOpen,\n'
        '    /// Save a native radinBLENDER project file.\n'
        '    RadinBlenderSave,\n'
        '}',
        "radinBLENDER project file dialog purposes",
    )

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
        '        match purpose {\n            Purpose::OpenPlace => {\n',
        '        match purpose {\n'
        '            Purpose::RadinBlenderOpen => {\n'
        '                let source = match std::fs::read_to_string(&path) {\n'
        '                    Ok(source) => source,\n'
        '                    Err(error) => { self.error(format!("Could not read radinBLENDER project: {error}")); return; }\n'
        '                };\n'
        '                let Some(context) = self.dialogs.ctx.clone() else { self.error("Project workspace is unavailable"); return; };\n'
        '                let state_id = egui::Id::new("radinblender.blender_workspace");\n'
        '                let mut load_error = None;\n'
        '                context.data_mut(|data| {\n'
        '                    let mut workspace = data.get_temp::<BlenderWorkspace>(state_id).unwrap_or_default();\n'
        '                    match workspace.load_project_json(&source) {\n'
        '                        Ok(()) => { data.insert_temp(state_id, workspace); },\n'
        '                        Err(error) => load_error = Some(error.to_string()),\n'
        '                    }\n'
        '                });\n'
        '                if let Some(error) = load_error { self.error(format!("Could not open radinBLENDER project: {error}")); }\n'
        '                else { self.info(format!("Opened radinBLENDER project: {}", path.display())); }\n'
        '            }\n'
        '            Purpose::RadinBlenderSave => {\n'
        '                let Some(context) = self.dialogs.ctx.clone() else { self.error("Project workspace is unavailable"); return; };\n'
        '                let state_id = egui::Id::new("radinblender.blender_workspace");\n'
        '                let workspace = context.data(|data| data.get_temp::<BlenderWorkspace>(state_id)).unwrap_or_default();\n'
        '                match workspace.save_project_json() {\n'
        '                    Ok(contents) => match std::fs::write(&path, contents) {\n'
        '                        Ok(()) => self.info(format!("Saved radinBLENDER project: {}", path.display())),\n'
        '                        Err(error) => self.error(format!("Could not save radinBLENDER project: {error}")),\n'
        '                    },\n'
        '                    Err(error) => self.error(format!("Could not serialize radinBLENDER project: {error}")),\n'
        '                }\n'
        '            }\n'
        '            Purpose::OpenPlace => {\n',
        "native Blender project open/save handling",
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
        '                if let Some(action) = workspace.take_project_file_action() {\n'
        '                    use crate::file_dialog::{Kind, Purpose};\n'
        '                    match action {\n'
        '                        radinblender_editor::ProjectFileAction::Open => {\n'
        '                            let dialog = rfd::AsyncFileDialog::new()\n'
        '                                .set_title("Open radinBLENDER project")\n'
        '                                .add_filter("radinBLENDER project", &["radin3d"]);\n'
        '                            self.ed.dialogs.start(Purpose::RadinBlenderOpen, dialog, Kind::PickFile);\n'
        '                        }\n'
        '                        radinblender_editor::ProjectFileAction::Save => {\n'
        '                            let dialog = rfd::AsyncFileDialog::new()\n'
        '                                .set_title("Save radinBLENDER project")\n'
        '                                .set_file_name("Untitled.radin3d")\n'
        '                                .add_filter("radinBLENDER project", &["radin3d"]);\n'
        '                            self.ed.dialogs.start(Purpose::RadinBlenderSave, dialog, Kind::SaveFile);\n'
        '                        }\n'
        '                    }\n'
        '                }\n'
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
    FILE_DIALOG.write_text(file_dialog, encoding="utf-8")
    print("Applied Blender tab, native project file dialogs, persistent layout identity, Android package identity, and app-shell integration.")
    print("The Blender workspace is available as a dock tab beside the Roblox viewport.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
