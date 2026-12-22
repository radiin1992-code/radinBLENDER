//! First interactive Blender-workspace panel layer.
//!
//! This crate edits the shared scene model through the same validated commands
//! that future viewport tools and automation will use. It is not yet wired into
//! the RUSTUDIO application shell and does not claim to render a 3D viewport.

use egui::{Context, DragValue};
use radinblender_core::{Scene, Transform};

pub struct BlenderWorkspace {
    scene: Scene,
    selected_object: Option<u64>,
    selected_face: usize,
    extrusion_distance: f32,
    status: String,
}

impl Default for BlenderWorkspace {
    fn default() -> Self {
        let mut scene = Scene::default();
        let selected_object = scene.add_cube("Cube", 2.0).ok();
        Self {
            scene,
            selected_object,
            selected_face: 1,
            extrusion_distance: 0.5,
            status: "Ready".to_owned(),
        }
    }
}

impl BlenderWorkspace {
    pub fn scene(&self) -> &Scene { &self.scene }
    pub fn selected_object(&self) -> Option<u64> { self.selected_object }
    pub fn status(&self) -> &str { &self.status }

    pub fn add_cube(&mut self) {
        match self.scene.add_cube("Cube", 2.0) {
            Ok(id) => {
                self.selected_object = Some(id);
                self.status = format!("Cube {id} created");
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected_object.take() {
            if self.scene.remove_object(id) {
                self.status = format!("Object {id} deleted");
            }
        }
        if self.selected_object.is_none() {
            self.selected_object = self.scene.objects().first().map(|object| object.id);
        }
    }

    pub fn extrude_selected_face(&mut self) {
        let Some(id) = self.selected_object else {
            self.status = "Select an object first".to_owned();
            return;
        };
        let Some(object) = self.scene.object_mut(id) else {
            self.status = "Selected object no longer exists".to_owned();
            self.selected_object = None;
            return;
        };
        match object.mesh.extrude_face(self.selected_face, self.extrusion_distance) {
            Ok(()) => self.status = format!("Face {} extruded", self.selected_face),
            Err(error) => self.status = error.to_string(),
        }
    }

    /// Draws touch-friendly floating editor panels. Docking and the real
    /// renderer viewport are intentionally left for the RUSTUDIO integration.
    pub fn show(&mut self, ctx: &Context) {
        egui::Window::new("BLENDER STUDIO")
            .default_pos([12.0, 12.0])
            .default_size([300.0, 72.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ Add Cube").clicked() { self.add_cube(); }
                    if ui.button("Delete").clicked() { self.delete_selected(); }
                });
            });

        egui::Window::new("Scene")
            .default_pos([12.0, 100.0])
            .default_size([190.0, 260.0])
            .resizable(true)
            .show(ctx, |ui| {
                let objects: Vec<(u64, String)> = self.scene.objects()
                    .iter()
                    .map(|object| (object.id, object.name.clone()))
                    .collect();
                for (id, name) in objects {
                    if ui.selectable_label(self.selected_object == Some(id), name).clicked() {
                        self.selected_object = Some(id);
                    }
                }
            });

        egui::Window::new("Object Properties")
            .default_pos([ctx.screen_rect().width() - 250.0, 100.0])
            .default_size([230.0, 390.0])
            .resizable(true)
            .show(ctx, |ui| {
                if let Some(id) = self.selected_object {
                    let mut face_count = 0;
                    if let Some(object) = self.scene.object_mut(id) {
                        ui.label(&object.name);
                        ui.separator();
                        transform_controls(ui, &mut object.transform);
                        ui.separator();
                        ui.label(format!("Vertices: {}", object.mesh.vertices.len()));
                        face_count = object.mesh.faces.len();
                        ui.label(format!("Faces: {face_count}"));
                    } else {
                        ui.label("No object selected");
                    }
                    ui.separator();
                    ui.label("Edit Mode · Face");
                    ui.add(DragValue::new(&mut self.selected_face)
                        .range(0..=face_count.saturating_sub(1)).prefix("Face "));
                    ui.add(DragValue::new(&mut self.extrusion_distance)
                        .speed(0.05).prefix("Distance "));
                    if ui.button("Extrude Face").clicked() {
                        self.extrude_selected_face();
                    }
                } else {
                    ui.label("No object selected");
                }
            });

        egui::Window::new("3D Viewport")
            .default_pos([220.0, 190.0])
            .default_size([360.0, 280.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("Viewport integration pending");
                        ui.label("The editable scene model is active.");
                        ui.label("The real wgpu viewport is the next integration task.");
                        ui.label("No fake 3D preview is shown here.");
                    });
                });
            });

        egui::Window::new("Status")
            .anchor(egui::Align2::LEFT_BOTTOM, [8.0, -8.0])
            .title_bar(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("radinBLENDER");
                    ui.separator();
                    ui.label(&self.status);
                });
            });
    }
}

fn transform_controls(ui: &mut egui::Ui, transform: &mut Transform) {
    ui.collapsing("Location", |ui| {
        ui.add(DragValue::new(&mut transform.translation.x).speed(0.1).prefix("X "));
        ui.add(DragValue::new(&mut transform.translation.y).speed(0.1).prefix("Y "));
        ui.add(DragValue::new(&mut transform.translation.z).speed(0.1).prefix("Z "));
    });
    ui.collapsing("Rotation (radians)", |ui| {
        ui.add(DragValue::new(&mut transform.rotation_euler.x).speed(0.01).prefix("X "));
        ui.add(DragValue::new(&mut transform.rotation_euler.y).speed(0.01).prefix("Y "));
        ui.add(DragValue::new(&mut transform.rotation_euler.z).speed(0.01).prefix("Z "));
    });
    ui.collapsing("Scale", |ui| {
        ui.add(DragValue::new(&mut transform.scale.x).speed(0.05).prefix("X "));
        ui.add(DragValue::new(&mut transform.scale.y).speed(0.05).prefix("Y "));
        ui.add(DragValue::new(&mut transform.scale.z).speed(0.05).prefix("Z "));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_starts_with_an_editable_cube() {
        let workspace = BlenderWorkspace::default();
        assert_eq!(workspace.scene().objects().len(), 1);
        assert!(workspace.selected_object().is_some());
        assert_eq!(workspace.scene().objects()[0].mesh.vertices.len(), 8);
    }

    #[test]
    fn add_and_delete_cube_updates_scene() {
        let mut workspace = BlenderWorkspace::default();
        workspace.add_cube();
        assert_eq!(workspace.scene().objects().len(), 2);
        workspace.delete_selected();
        assert_eq!(workspace.scene().objects().len(), 1);
    }

    #[test]
    fn extrude_command_changes_real_mesh_topology() {
        let mut workspace = BlenderWorkspace::default();
        workspace.extrude_selected_face();
        let object = workspace.scene().object(workspace.selected_object().unwrap()).unwrap();
        assert_eq!(object.mesh.vertices.len(), 12);
        assert_eq!(object.mesh.faces.len(), 11);
    }
}
