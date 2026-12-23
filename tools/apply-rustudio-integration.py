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
MAIN = UPSTREAM / "src" / "main.rs"
LIB = UPSTREAM / "src" / "lib.rs"
ICONS = UPSTREAM / "src" / "icons.rs"
ANDROID_LIB = UPSTREAM / "crates" / "rustudio-android" / "src" / "lib.rs"
ACTIVITY = UPSTREAM / "tools" / "android" / "java" / "io" / "github" / "rippelz" / "rustudio" / "RustudioActivity.java"
DOCS_PROVIDER = UPSTREAM / "tools" / "android" / "java" / "io" / "github" / "rippelz" / "rustudio" / "RustudioDocumentsProvider.java"
KEEP_ALIVE = UPSTREAM / "tools" / "android" / "java" / "io" / "github" / "rippelz" / "rustudio" / "KeepAliveService.java"
MCP_UI = UPSTREAM / "src" / "mcp" / "ui.rs"
BETA_FEATURES = UPSTREAM / "src" / "beta_features.rs"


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



def write_radinblender_icon(path: Path, size: int) -> None:
    """Create a dependency-free dark RGBA PNG with a geometric RB monogram."""
    import binascii
    import struct
    import zlib

    pixels = bytearray(size * size * 4)
    for y in range(size):
        t = y / max(1, size - 1)
        for x in range(size):
            i = (y * size + x) * 4
            pixels[i:i + 4] = bytes((9 + int(5 * t), 17 + int(8 * t), 31 + int(14 * t), 255))

    def line(a, b, width, color):
        ax, ay = a[0] * size, a[1] * size
        bx, by = b[0] * size, b[1] * size
        radius = width * size * 0.5
        dx, dy = bx - ax, by - ay
        length2 = dx * dx + dy * dy
        for py in range(max(0, int(min(ay, by) - radius - 1)), min(size, int(max(ay, by) + radius + 2))):
            for px in range(max(0, int(min(ax, bx) - radius - 1)), min(size, int(max(ax, bx) + radius + 2))):
                t = 0.0 if length2 == 0 else max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / length2))
                ex, ey = ax + t * dx, ay + t * dy
                if (px - ex) ** 2 + (py - ey) ** 2 <= radius * radius:
                    i = (py * size + px) * 4
                    pixels[i:i + 4] = bytes((*color, 255))

    cyan = (73, 220, 207)
    amber = (255, 174, 76)
    for a, b, color in [
        ((0.31, 0.76), (0.31, 0.25), cyan),
        ((0.31, 0.25), (0.65, 0.25), cyan),
        ((0.65, 0.25), (0.65, 0.49), cyan),
        ((0.65, 0.49), (0.31, 0.49), cyan),
        ((0.48, 0.49), (0.73, 0.77), amber),
        ((0.72, 0.19), (0.82, 0.25), amber),
        ((0.82, 0.25), (0.72, 0.31), amber),
    ]:
        line(a, b, 0.075 if color == cyan else 0.04, color)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", binascii.crc32(kind + data) & 0xffffffff)

    rows = b"".join(b"\x00" + bytes(pixels[y * size * 4:(y + 1) * size * 4]) for y in range(size))
    png = (b"\x89PNG\r\n\x1a\n"
           + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(rows, 9))
           + chunk(b"IEND", b""))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png)


def main() -> int:
    required = [CARGO, APP, MANIFEST, LAYOUT_STORE, PANELS, FILE_DIALOG, MAIN, LIB, ICONS, ANDROID_LIB, ACTIVITY, DOCS_PROVIDER, KEEP_ALIVE, MCP_UI, BETA_FEATURES]
    if not all(path.is_file() for path in required):
        print("RUSTUDIO submodule is missing. Run: git submodule update --init --recursive", file=sys.stderr)
        return 2

    cargo = CARGO.read_text(encoding="utf-8")
    app = APP.read_text(encoding="utf-8")
    manifest = MANIFEST.read_text(encoding="utf-8")
    layout_store = LAYOUT_STORE.read_text(encoding="utf-8")
    panels = PANELS.read_text(encoding="utf-8")
    file_dialog = FILE_DIALOG.read_text(encoding="utf-8")
    main_source = MAIN.read_text(encoding="utf-8")
    lib_source = LIB.read_text(encoding="utf-8")
    icons_source = ICONS.read_text(encoding="utf-8")
    android_lib = ANDROID_LIB.read_text(encoding="utf-8")
    activity = ACTIVITY.read_text(encoding="utf-8")
    docs_provider = DOCS_PROVIDER.read_text(encoding="utf-8")
    keep_alive = KEEP_ALIVE.read_text(encoding="utf-8")
    mcp_ui = MCP_UI.read_text(encoding="utf-8")
    beta_features = BETA_FEATURES.read_text(encoding="utf-8")

    file_dialog = replace_once(
        file_dialog,
        '    GeneratorImage,\n}',
        '    GeneratorImage,\n'
        '    /// Open a native radinBLENDER project file.\n'
        '    RadinBlenderOpen,\n'
        '    /// Save a native radinBLENDER project file.\n'
        '    RadinBlenderSave,\n'
        '    /// Export a native Blender scene as GLB.\n'
        '    RadinBlenderExport,\n'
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
        '            Purpose::RadinBlenderExport => {\n'
        '                let Some(context) = self.dialogs.ctx.clone() else { self.error("Project workspace is unavailable"); return; };\n'
        '                let state_id = egui::Id::new("radinblender.blender_workspace");\n'
        '                let workspace = context.data(|data| data.get_temp::<BlenderWorkspace>(state_id)).unwrap_or_default();\n'
        '                match workspace.export_glb_bytes() {\n'
        '                    Ok(bytes) => match std::fs::write(&path, bytes) {\n'
        '                        Ok(()) => self.info(format!("Exported GLB: {}", path.display())),\n'
        '                        Err(error) => self.error(format!("Could not write GLB export: {error}")),\n'
        '                    },\n'
        '                    Err(error) => self.error(format!("Could not export GLB: {error}")),\n'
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
        '            Tab::Viewport => "Roblox Workspace",\n            Tab::Blender => "Blender Studio",\n',
        "Blender tab title",
    )
    app = replace_once(
        app,
        '    let mut dock = DockState::new(vec![Tab::Viewport]);\n',
        '    let mut dock = DockState::new(vec![Tab::Blender, Tab::Viewport]);\n',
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
        '                        radinblender_editor::ProjectFileAction::ExportGlb => {\n'
        '                            let dialog = rfd::AsyncFileDialog::new()\n'
        '                                .set_title("Export GLB scene")\n'
        '                                .set_file_name("Untitled.glb")\n'
        '                                .add_filter("glTF Binary", &["glb"]);\n'
        '                            self.ed.dialogs.start(Purpose::RadinBlenderExport, dialog, Kind::SaveFile);\n'
        '                        }\n'
        '                    }\n'
        '                }\n'
        '                context.data_mut(|data| data.insert_temp(state_id, workspace));\n'
        '            }\n'
        '            Tab::Viewport => {\n                self.ed.ui.play_server_drawn = true;\n',
        "Blender workspace tab renderer",
    )

    app = replace_once(
        app,
        '        strip_disabled_native_tabs(&mut dock, &mut panels, &ed);\n',
        '        // Ensure older saved layouts also expose the Blender workspace.\n'
        '        if dock.find_tab(&Tab::Blender).is_none() {\n'
        '            dock.push_to_focused_leaf(Tab::Blender);\n'
        '        }\n'
        '        // Make Blender Studio the initially visible workspace, not merely a hidden tab.\n'
        '        if let Some(location) = dock.find_tab(&Tab::Blender) {\n'
        '            let _ = dock.set_active_tab(location);\n'
        '        }\n'
        '        strip_disabled_native_tabs(&mut dock, &mut panels, &ed);\n',
        "migrate saved layouts to include Blender Studio",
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

    # User-facing branding. Keep upstream JNI class/package names internal.
    lib_source = replace_once(lib_source, '.with_title("rustudio")', '.with_title("radinBLENDER")', "desktop window title")
    lib_source = replace_once(lib_source, '.with_app_id("rustudio")', '.with_app_id("radinblender")', "desktop application identity")
    lib_source = replace_once(lib_source, '"Rustudio {} ({}) on {}/{}"', '"radinBLENDER {} ({}) on {}/{}"', "application version label")
    main_source = replace_all(main_source, "Rustudio", "radinBLENDER", "desktop startup text")
    android_lib = replace_all(android_lib, '"Starting Rustudio Android', '"Starting radinBLENDER Android', "Android startup log")
    android_lib = replace_all(android_lib, '"Rustudio Android exited cleanly"', '"radinBLENDER Android exited cleanly"', "Android exit log")
    android_lib = replace_all(android_lib, '"Rustudio Android startup or event loop failed:', '"radinBLENDER Android startup or event loop failed:', "Android error log")
    android_lib = replace_all(android_lib, '"Rustudio could not start:', '"radinBLENDER could not start:', "Android error dialog body")
    android_lib = replace_all(android_lib, '"Rustudio failed to start"', '"radinBLENDER failed to start"', "Android error dialog title")

    activity = replace_all(activity, '"Rustudio"', '"radinBLENDER"', "Android activity labels")
    activity = replace_all(activity, 'choose Rustudio to browse this folder', 'choose radinBLENDER to browse this folder', "Android Files guidance")
    activity = replace_all(activity, 'Pictures/Rustudio', 'Pictures/radinBLENDER', "Android screenshot folder")
    docs_provider = replace_all(docs_provider, '"Rustudio"', '"radinBLENDER"', "Android Files provider title")
    docs_provider = replace_all(docs_provider, '"Addons, Plugins, AutoSaves, Logs"', '"Projects, Assets, AutoSaves, Logs, Exports"', "Android Files provider summary")
    keep_alive = replace_all(keep_alive, '"Rustudio session active"', '"radinBLENDER session active"', "Android notification title")
    keep_alive = replace_all(keep_alive, 'Keeps Rustudio alive in the background', 'Keeps radinBLENDER active in the background', "Android notification description")
    keep_alive = replace_all(keep_alive, 'Keeping your project alive in the background.', 'Keeping your 3D workspace active in the background.', "Android notification body")
    mcp_ui = replace_all(mcp_ui, '"Rustudio Web"', '"radinBLENDER Web"', "MCP web panel title")
    mcp_ui = replace_all(mcp_ui, '"Rustudio MCP"', '"radinBLENDER MCP"', "MCP panel title")
    mcp_ui = replace_all(mcp_ui, '"Token auth is off — any local app can control Rustudio."', '"Token auth is off — any local app can control radinBLENDER."', "MCP security warning")
    mcp_ui = replace_all(mcp_ui, '"Keep Rustudio Web in the foreground while an agent calls tools (iOS pauses background tabs)."', '"Keep radinBLENDER Web in the foreground while an agent calls tools (iOS pauses background tabs)."', "MCP web foreground hint")
    mcp_ui = replace_all(mcp_ui, '"Keep Rustudio in the foreground while an agent calls tools (mobile OSes pause background apps)."', '"Keep radinBLENDER in the foreground while an agent calls tools (mobile OSes pause background apps)."', "MCP foreground hint")
    beta_features = replace_all(beta_features, '"Restart Rustudio to apply these changes."', '"Restart radinBLENDER to apply these changes."', "restart notice")

    manifest = replace_all(manifest, 'Keeps the active Rustudio 3D editor session', 'Keeps the active radinBLENDER 3D workspace', "Android foreground service description")

    # Project-owned geometric RB icon, generated without external Python packages.
    icons_source = replace_all(icons_source, '../assets/icons/rustudio-256.png', '../assets/icons/radinblender-256.png', "app icon asset")
    icons_source = replace_all(icons_source, '../assets/icons/rustudio-christmas-64.png', '../assets/icons/radinblender-64.png', "compact app icon asset")
    icons_source = replace_all(icons_source, 'rustudio-menu-logo', 'radinblender-menu-logo', "menu logo cache key")
    icons_source = replace_all(icons_source, 'rustudio-app-icon', 'radinblender-app-icon', "window logo cache key")
    icons_source = replace_all(icons_source, 'embedded Rustudio icon', 'embedded radinBLENDER icon', "icon validation text")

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

    write_radinblender_icon(UPSTREAM / "assets" / "icons" / "radinblender-256.png", 256)
    write_radinblender_icon(UPSTREAM / "assets" / "icons" / "radinblender-64.png", 64)
    CARGO.write_text(cargo, encoding="utf-8")
    APP.write_text(app, encoding="utf-8")
    MANIFEST.write_text(manifest, encoding="utf-8")
    LAYOUT_STORE.write_text(layout_store, encoding="utf-8")
    PANELS.write_text(panels, encoding="utf-8")
    FILE_DIALOG.write_text(file_dialog, encoding="utf-8")
    MAIN.write_text(main_source, encoding="utf-8")
    LIB.write_text(lib_source, encoding="utf-8")
    ICONS.write_text(icons_source, encoding="utf-8")
    ANDROID_LIB.write_text(android_lib, encoding="utf-8")
    ACTIVITY.write_text(activity, encoding="utf-8")
    DOCS_PROVIDER.write_text(docs_provider, encoding="utf-8")
    KEEP_ALIVE.write_text(keep_alive, encoding="utf-8")
    MCP_UI.write_text(mcp_ui, encoding="utf-8")
    BETA_FEATURES.write_text(beta_features, encoding="utf-8")
    print("Applied radinBLENDER branding, custom icon, Blender-first startup, native project dialogs, and workspace integration.")
    print("The Blender workspace opens first; Roblox editing remains a separate workspace tab.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
