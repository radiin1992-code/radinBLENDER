//! First interactive Blender-style workspace.
//!
//! The viewport in this crate is an egui painter-based 3D preview with an
//! orbit camera. It is intentionally a lightweight editor preview; integration
//! with RUSTUDIO's wgpu scene renderer remains a separate next step.

mod mcp_bridge;
mod glb_export;

use egui::{Color32, DragValue, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use serde_json::{json, Value};
use std::collections::HashMap;
use crate::mcp_bridge::{McpAck, McpBridge, McpEvent};
use radinblender_core::{Mesh, ProjectError, ProjectFile, Scene, Transform, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectionMode { Object, Vertex, Edge, Face }

/// A native project-file operation requested by the workspace UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectFileAction { Open, Save, ExportGlb }

#[derive(Clone, Copy, Debug)]
struct OrbitCamera {
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    fov: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self { yaw:0.72,pitch:0.48,distance:7.0,target:Vec3::ZERO,fov:50.0 }
    }
}

#[derive(Clone, Copy)]
struct ObjectVisual { visible: bool, color: Color32, roughness: f32, metalness: f32, opacity: f32 }
impl Default for ObjectVisual { fn default() -> Self { Self { visible:true, color:Color32::from_rgb(170,184,205), roughness:0.65, metalness:0.0, opacity:1.0 } } }

#[derive(Clone)]
pub struct BlenderWorkspace {
    scene: Scene,
    history: Vec<Scene>,
    history_index: usize,
    selected_object: Option<u64>,
    selection_mode: SelectionMode,
    selected_face: usize,
    selected_vertex: usize,
    selected_edge: usize,
    edge_delta: Vec3,
    vertex_drag: Option<(u64, usize, Pos2, Vec3)>,
    vertex_axis: Option<usize>,
    extrusion_distance: f32,
    inset_thickness: f32,
    camera: OrbitCamera,
    object_visuals: HashMap<u64,ObjectVisual>,
    ambient_intensity: f32,
    key_intensity: f32,
    key_color: Color32,
    key_position: Vec3,
    last_export: Option<Value>,
    show_scene_panel: bool,
    show_properties_panel: bool,
    show_project_panel: bool,
    project_json_buffer: String,
    pending_project_file_action: Option<ProjectFileAction>,
    status: String,
    mcp_bridge: McpBridge,
}

impl Default for BlenderWorkspace {
    fn default() -> Self {
        let mut scene = Scene::default();
        let selected_object = scene.add_cube("Cube", 2.0).ok();
        Self {
            history: vec![scene.clone()],
            history_index: 0,
            scene,
            selected_object,
            selection_mode: SelectionMode::Object,
            selected_face: 1,
            selected_vertex: 0,
            selected_edge: 0,
            edge_delta: Vec3::ZERO,
            vertex_drag: None,
            vertex_axis: None,
            extrusion_distance: 0.5,
            inset_thickness: 0.2,
            camera: OrbitCamera::default(),
            object_visuals:HashMap::new(), ambient_intensity:0.45, key_intensity:1.0,
            key_color:Color32::WHITE, key_position:Vec3::new(0.35,0.8,0.45), last_export:None,
            show_scene_panel: false,
            show_properties_panel: false,
            show_project_panel: false,
            project_json_buffer: String::new(),
            pending_project_file_action: None,
            status: "Ready · Cube created".to_owned(),
            mcp_bridge: McpBridge::default(),
        }
    }
}

impl BlenderWorkspace {
    pub fn scene(&self) -> &Scene { &self.scene }
    pub fn selected_object(&self) -> Option<u64> { self.selected_object }
    pub fn selected_face(&self) -> usize { self.selected_face }
    pub fn status(&self) -> &str { &self.status }

    /// Take a pending native file action once; the RUSTUDIO shell owns the platform picker.
    pub fn take_project_file_action(&mut self) -> Option<ProjectFileAction> {
        self.pending_project_file_action.take()
    }


    fn process_mcp_events(&mut self) {
        for event in self.mcp_bridge.take_events() {
            let McpEvent::Commands { items, ack } = event;
                let mut command_ids = Vec::new();
                let mut results = Vec::new();
                for item in items {
                    let command_id = item.get("command_id").and_then(Value::as_str).unwrap_or("").to_owned();
                    let (ok, message) = self.execute_mcp_command(&item);
                    if !command_id.is_empty() {
                        command_ids.push(command_id.clone());
                        results.push(json!({"command_id": command_id, "ok": ok, "message": message}));
                    }
                }
                let _ = ack.send(McpAck { command_ids, results });
        }
    }

    fn execute_mcp_command(&mut self, command: &Value) -> (bool, String) {
        let kind = command.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "load_asset" {
            return (false, "This native Blender workspace does not yet have the GLB/FBX asset importer. The build remains available in the Monsteria engine.".to_owned());
        }
        if kind != "scene_command" {
            return (false, "Unsupported MCP event type".to_owned());
        }
        let action = command.get("action").and_then(Value::as_str).unwrap_or("");
        let object_name = command.get("object_name").and_then(Value::as_str).unwrap_or("");
        let find_id = |scene: &Scene, name: &str| scene.objects().iter().find(|object| object.name == name).map(|object| object.id);
        match action {
            "create_primitive" => {
                let primitive = command.get("primitive").and_then(Value::as_str).unwrap_or("cube");
                let mesh = match primitive {
                    "cube" => Mesh::cube(2.0),
                    "plane" => Mesh::plane(2.0),
                    "cylinder" => Mesh::cylinder(1.0, 2.0, 24),
                    "sphere" | "icosphere" => Mesh::uv_sphere(1.0, 24, 12),
                    _ => return (false, format!("Primitive '{primitive}' is not supported by the current native mesh engine")),
                };
                let name = if object_name.trim().is_empty() { format!("{} MCP", primitive) } else { object_name.to_owned() };
                match mesh.and_then(|mesh| self.scene.add_mesh(name.clone(), mesh)) {
                    Ok(id) => {
                        if let Some(object) = self.scene.object_mut(id) {
                            if let Some(position) = command.get("position").and_then(json_vec3) { object.transform.translation = position; }
                            if let Some(scale) = command.get("scale").and_then(json_vec3) { object.transform.scale = scale; }
                        }
                        let mut visual=ObjectVisual::default();
                        if let Some(hex)=command.get("color").and_then(Value::as_str) { if let Some(color)=parse_hex_color(hex) { visual.color=color; } }
                        self.object_visuals.insert(id,visual);
                        self.selected_object = Some(id);
                        self.record_history();
                        (true, format!("Created {name} in the native Blender scene."))
                    }
                    Err(error) => (false, error.to_string()),
                }
            }
            "transform_object" => {
                let Some(id) = find_id(&self.scene, object_name) else { return (false, format!("Object '{object_name}' was not found")); };
                let Some(current) = self.scene.object(id).map(|object| object.transform) else { return (false, "Object no longer exists".to_owned()); };
                let position = command.get("position").and_then(json_vec3).unwrap_or(current.translation);
                let rotation = command.get("rotation").and_then(json_vec3).unwrap_or(current.rotation_euler);
                let scale = command.get("scale").and_then(json_vec3).unwrap_or(current.scale);
                if scale.x == 0.0 || scale.y == 0.0 || scale.z == 0.0 {
                    return (false, "Scale components cannot be zero".to_owned());
                }
                if !position.is_finite() || !rotation.is_finite() || !scale.is_finite() {
                    return (false, "Transform values must be finite 3D vectors".to_owned());
                }
                if let Some(object) = self.scene.object_mut(id) {
                    object.transform.translation = position;
                    object.transform.rotation_euler = rotation;
                    object.transform.scale = scale;
                }
                self.selected_object = Some(id);
                self.record_history();
                (true, format!("Updated transform for '{object_name}'."))
            }
            "rename_object" => {
                let Some(id) = find_id(&self.scene, object_name) else { return (false, format!("Object '{object_name}' was not found")); };
                let new_name = command.get("new_name").and_then(Value::as_str).unwrap_or("").trim();
                if new_name.is_empty() { return (false, "A new object name is required".to_owned()); }
                if let Some(object) = self.scene.object_mut(id) { object.name = new_name.to_owned(); }
                self.record_history();
                (true, format!("Renamed '{object_name}' to '{new_name}'."))
            }
            "delete_object" => {
                let Some(id) = find_id(&self.scene, object_name) else { return (false, format!("Object '{object_name}' was not found")); };
                self.scene.remove_object(id);
                self.object_visuals.remove(&id);
                if self.selected_object == Some(id) { self.selected_object = self.scene.objects().first().map(|object| object.id); }
                self.record_history();
                (true, format!("Deleted '{object_name}'."))
            }
            "duplicate_object" => {
                let Some(id) = find_id(&self.scene, object_name) else { return (false, format!("Object '{object_name}' was not found")); };
                let Some(source) = self.scene.object(id).cloned() else { return (false, "Object no longer exists".to_owned()); };
                let new_name = format!("{} Copy", source.name);
                match self.scene.add_mesh(new_name.clone(), source.mesh) {
                    Ok(new_id) => {
                        if let Some(copy) = self.scene.object_mut(new_id) {
                            copy.transform = source.transform;
                            copy.transform.translation.x += 1.0;
                        }
                        self.object_visuals.insert(new_id,self.object_visuals.get(&id).copied().unwrap_or_default());
                        self.selected_object = Some(new_id);
                        self.record_history();
                        (true, format!("Duplicated '{object_name}' as '{new_name}'."))
                    }
                    Err(error) => (false, error.to_string()),
                }
            }
            "set_material" => {
                let Some(id)=find_id(&self.scene,object_name) else { return (false,format!("Object '{object_name}' was not found")); };
                let mut v=self.object_visuals.get(&id).copied().unwrap_or_default();
                if let Some(h)=command.get("color").and_then(Value::as_str) { let Some(c)=parse_hex_color(h) else { return (false,"Material color must be #RRGGBB".to_owned()); }; v.color=c; }
                for (field,slot) in [("roughness",&mut v.roughness),("metalness",&mut v.metalness),("opacity",&mut v.opacity)] {
                    if let Some(n)=command.get(field).and_then(Value::as_f64) { if !n.is_finite() || !(0.0..=1.0).contains(&n) { return (false,format!("{field} must be 0..1")); } *slot=n as f32; }
                }
                if command.get("transparent").and_then(Value::as_bool)==Some(false) { v.opacity=1.0; }
                self.object_visuals.insert(id,v); self.selected_object=Some(id);
                (true,format!("Material applied to '{object_name}' in viewport."))
            }
            "set_visibility" => {
                let Some(id)=find_id(&self.scene,object_name) else { return (false,format!("Object '{object_name}' was not found")); };
                let Some(visible)=command.get("visible").and_then(Value::as_bool) else { return (false,"visible must be boolean".to_owned()); };
                let mut v=self.object_visuals.get(&id).copied().unwrap_or_default(); v.visible=visible; self.object_visuals.insert(id,v);
                (true,format!("Visibility for '{object_name}' set to {visible}."))
            }
            "set_camera" => {
                let mut next = self.camera;
                if let Some(target) = command.get("target").and_then(json_vec3) { next.target = target; }
                if let Some(position) = command.get("position").and_then(json_vec3) {
                    let delta = position - next.target;
                    let distance = (delta.x*delta.x + delta.y*delta.y + delta.z*delta.z).sqrt();
                    if !distance.is_finite() || distance < 0.25 {
                        return (false, "Camera position must be at least 0.25 units from target".to_owned());
                    }
                    next.distance = distance;
                    next.yaw = delta.x.atan2(delta.z);
                    next.pitch = (delta.y/distance).clamp(-0.98,0.98).asin();
                }
                if let Some(value) = command.get("fov").and_then(Value::as_f64) {
                    if !value.is_finite() || !(10.0..=100.0).contains(&value) {
                        return (false, "Camera fov must be 10..100".to_owned());
                    }
                    next.fov = value as f32;
                }
                self.camera = next;
                (true, "Native orbit camera updated.".to_owned())
            },
            "set_lighting" => {
                let mut ambient = self.ambient_intensity;
                let mut key = self.key_intensity;
                let mut color = self.key_color;
                let mut position = self.key_position;
                if let Some(value)=command.get("ambient_intensity").and_then(Value::as_f64) {
                    if !value.is_finite() || !(0.0..=5.0).contains(&value) { return (false,"ambient_intensity must be 0..5".to_owned()); }
                    ambient=value as f32;
                }
                if let Some(value)=command.get("key_intensity").and_then(Value::as_f64) {
                    if !value.is_finite() || !(0.0..=10.0).contains(&value) { return (false,"key_intensity must be 0..10".to_owned()); }
                    key=value as f32;
                }
                if let Some(hex)=command.get("key_color").and_then(Value::as_str) {
                    let Some(parsed)=parse_hex_color(hex) else { return (false,"key_color must be #RRGGBB".to_owned()); };
                    color=parsed;
                }
                if let Some(value)=command.get("key_position").and_then(json_vec3) { position=value; }
                self.ambient_intensity=ambient;
                self.key_intensity=key;
                self.key_color=color;
                self.key_position=position;
                (true,"Native viewport lighting updated.".to_owned())
            },
            "export_scene" => {
                let Some(command_id)=command.get("command_id").and_then(Value::as_str) else { return (false,"Export command is missing command_id".to_owned()); };
                let bytes=match glb_export::export_scene(&self.scene,&self.object_visuals) { Ok(data)=>data,Err(error)=>return (false,error) };
                match self.mcp_bridge.upload_glb(bytes) {
                    Ok(response) => {
                        let job_id=response.get("job_id").and_then(Value::as_str).unwrap_or("").to_owned();
                        if job_id.is_empty() { return (false,"Backend returned no job_id for GLB export".to_owned()); }
                        self.last_export=Some(json!({"command_id":command_id,"job_id":job_id,"asset":response.get("asset").cloned().unwrap_or(Value::Null)}));
                        (true,format!("Exported live scene as GLB ({job_id})."))
                    }
                    Err(error)=>(false,format!("GLB upload failed: {error}"))
                }
            },
            _ => (false, format!("Unsupported MCP action '{action}'")),
        }
    }

    fn publish_mcp_scene_state(&mut self) {
        let objects: Vec<Value> = self.scene.objects().iter().map(|object| {
            let visual=self.object_visuals.get(&object.id).copied().unwrap_or_default();
            json!({
            "name": object.name,
            "type": "Mesh",
            "position": [object.transform.translation.x, object.transform.translation.y, object.transform.translation.z],
            "rotation": [object.transform.rotation_euler.x, object.transform.rotation_euler.y, object.transform.rotation_euler.z],
            "scale": [object.transform.scale.x, object.transform.scale.y, object.transform.scale.z],
            "visible": visual.visible,
            "material":{"color":format!("#{:02x}{:02x}{:02x}",visual.color.r(),visual.color.g(),visual.color.b()),"roughness":visual.roughness,"metalness":visual.metalness,"opacity":visual.opacity},
            "mesh": {"vertex_count": object.mesh.vertices.len(), "face_count": object.mesh.faces.len(), "material_count": 1}
        })}).collect();
        let selected = self.selected_object.and_then(|id| self.scene.object(id)).map(|object| object.name.clone()).unwrap_or_default();
        let state = json!({
            "objects": objects,
            "selected": selected,
            "camera": {"yaw":self.camera.yaw,"pitch":self.camera.pitch,"distance":self.camera.distance,"target":[self.camera.target.x,self.camera.target.y,self.camera.target.z],"fov":self.camera.fov},
            "last_export": self.last_export.clone(),
            "lighting":{"ambient_intensity":self.ambient_intensity,"key_intensity":self.key_intensity,"key_color":format!("#{:02x}{:02x}{:02x}",self.key_color.r(),self.key_color.g(),self.key_color.b()),"key_position":[self.key_position.x,self.key_position.y,self.key_position.z]}
        });
        self.mcp_bridge.publish_state_if_due(state);
    }

    fn record_history(&mut self) {
        if self.history.get(self.history_index) == Some(&self.scene) {
            return;
        }
        self.history.truncate(self.history_index + 1);
        self.history.push(self.scene.clone());
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        self.history_index = self.history.len().saturating_sub(1);
    }

    pub fn undo(&mut self) {
        if self.history_index == 0 {
            self.status = "Nothing to undo".to_owned();
            return;
        }
        self.history_index -= 1;
        self.scene = self.history[self.history_index].clone();
        if self.selected_object.is_none_or(|id| self.scene.object(id).is_none()) {
            self.selected_object = self.scene.objects().first().map(|object| object.id);
        }
        self.status = "Undo".to_owned();
    }

    pub fn redo(&mut self) {
        if self.history_index + 1 >= self.history.len() {
            self.status = "Nothing to redo".to_owned();
            return;
        }
        self.history_index += 1;
        self.scene = self.history[self.history_index].clone();
        if self.selected_object.is_none_or(|id| self.scene.object(id).is_none()) {
            self.selected_object = self.scene.objects().first().map(|object| object.id);
        }
        self.status = "Redo".to_owned();
    }

    /// Serialize the editable scene into the versioned native project format.
    pub fn save_project_json(&self) -> Result<String, ProjectError> {
        ProjectFile::new(self.scene.clone()).to_json()
    }

    /// Replace the current scene only after the entire project has validated.
    pub fn load_project_json(&mut self, source: &str) -> Result<(), ProjectError> {
        let project = ProjectFile::from_json(source)?;
        self.scene = project.scene;
        self.history = vec![self.scene.clone()];
        self.history_index = 0;
        self.selected_object = self.scene.objects().first().map(|object| object.id);
        self.selected_face = 0;
        self.status = "Project loaded".to_owned();
        Ok(())
    }

    /// Copy the current project into the editable JSON transfer buffer.
    pub fn export_glb_bytes(&self) -> Result<Vec<u8>, String> { glb_export::export_scene(&self.scene, &self.object_visuals) }

    pub fn export_project_to_buffer(&mut self) {
        match self.save_project_json() {
            Ok(json) => {
                self.project_json_buffer = json;
                self.status = "Project JSON prepared in transfer panel".to_owned();
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    /// Load a project from the JSON transfer buffer after full validation.
    pub fn import_project_from_buffer(&mut self) {
        let source = self.project_json_buffer.clone();
        match self.load_project_json(&source) {
            Ok(()) => self.status = "Project imported from JSON buffer".to_owned(),
            Err(error) => self.status = error.to_string(),
        }
    }

    pub fn add_cube(&mut self) {
        match self.scene.add_cube("Cube", 2.0) {
            Ok(id) => {
                self.selected_object = Some(id);
                self.status = format!("Cube {id} created");
                self.record_history();
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn add_mesh_primitive(&mut self, name: &str, mesh: Result<Mesh, radinblender_core::MeshError>) {
        match mesh.and_then(|mesh| self.scene.add_mesh(name, mesh)) {
            Ok(id) => {
                self.selected_object = Some(id);
                self.status = format!("{name} {id} created");
                self.record_history();
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    pub fn add_plane(&mut self) {
        self.add_mesh_primitive("Plane", Mesh::plane(2.0));
    }

    pub fn add_cylinder(&mut self) {
        self.add_mesh_primitive("Cylinder", Mesh::cylinder(1.0, 2.0, 24));
    }

    pub fn add_sphere(&mut self) {
        self.add_mesh_primitive("UV Sphere", Mesh::uv_sphere(1.0, 24, 12));
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected_object.take() {
            if self.scene.remove_object(id) {
                self.status = format!("Object {id} deleted");
                self.record_history();
            }
        }
        if self.selected_object.is_none() {
            self.selected_object = self.scene.objects().first().map(|object| object.id);
        }
    }

    pub fn set_selected_vertex_position(&mut self, position: Vec3) {
        let Some(id) = self.selected_object else {
            self.status = "Select an object first".to_owned();
            return;
        };
        let result = match self.scene.object_mut(id) {
            Some(object) => object.mesh.set_vertex_position(self.selected_vertex, position),
            None => {
                self.status = "Selected object no longer exists".to_owned();
                return;
            }
        };
        match result {
            Ok(()) => {
                self.status = format!("Vertex {} updated", self.selected_vertex);
                self.record_history();
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    /// Move the currently selected edge's two vertices together.
    pub fn translate_selected_edge(&mut self, delta: Vec3) {
        let Some(id) = self.selected_object else {
            self.status = "Select an object first".to_owned();
            return;
        };
        let Some(object) = self.scene.object_mut(id) else {
            self.status = "Selected object no longer exists".to_owned();
            self.selected_object = None;
            return;
        };
        let mut edges = std::collections::BTreeSet::new();
        for face in &object.mesh.faces {
            for i in 0..face.len() {
                let a = face[i];
                let b = face[(i + 1) % face.len()];
                edges.insert((a.min(b), a.max(b)));
            }
        }
        let Some(edge) = edges.into_iter().nth(self.selected_edge) else {
            self.status = "Selected edge no longer exists".to_owned();
            return;
        };
        match object.mesh.translate_edge(edge, delta) {
            Ok(()) => {
                self.status = format!("Edge {} moved", self.selected_edge);
                self.record_history();
            }
            Err(error) => self.status = error.to_string(),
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
            Ok(()) => {
                self.status = format!("Face {} extruded", self.selected_face);
                self.record_history();
            },
            Err(error) => self.status = error.to_string(),
        }
    }

    pub fn delete_selected_face(&mut self) {
        let Some(id) = self.selected_object else { self.status = "Select an object first".to_owned(); return; };
        let Some(object) = self.scene.object_mut(id) else { self.status = "Selected object no longer exists".to_owned(); self.selected_object = None; return; };
        match object.mesh.delete_face(self.selected_face) {
            Ok(()) => {
                self.selected_face = self.selected_face.min(object.mesh.faces.len().saturating_sub(1));
                self.status = "Selected face deleted".to_owned();
                self.record_history();
            },
            Err(error) => self.status = error.to_string(),
        }
    }

    pub fn inset_selected_face(&mut self) {
        let Some(id) = self.selected_object else { self.status = "Select an object first".to_owned(); return; };
        let Some(object) = self.scene.object_mut(id) else { self.status = "Selected object no longer exists".to_owned(); self.selected_object = None; return; };
        match object.mesh.inset_face(self.selected_face, self.inset_thickness) {
            Ok(()) => { self.status = format!("Face {} inset", self.selected_face); self.record_history(); },
            Err(error) => self.status = error.to_string(),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.process_mcp_events();
        self.publish_mcp_scene_state();
        {
            let style = ui.style_mut();
            style.visuals.panel_fill = Color32::from_rgb(13, 19, 32);
            style.visuals.window_fill = Color32::from_rgb(17, 25, 41);
            style.visuals.extreme_bg_color = Color32::from_rgb(8, 13, 23);
            style.visuals.faint_bg_color = Color32::from_rgb(25, 35, 54);
            style.visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(17, 25, 41);
            style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 40, 60);
            style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(39, 61, 82);
            style.visuals.widgets.active.bg_fill = Color32::from_rgb(31, 91, 94);
            style.visuals.selection.bg_fill = Color32::from_rgb(34, 111, 111);
            style.spacing.item_spacing = Vec2::new(8.0, 7.0);
        }
        ui.vertical(|ui| {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("RB").size(25.0).strong().color(Color32::from_rgb(73, 220, 207)));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("radinBLENDER").size(19.0).strong().color(Color32::from_rgb(238, 244, 250)));
                        ui.label(egui::RichText::new("3D CREATION WORKSPACE  /  MOBILE EDITION").size(9.0).strong().color(Color32::from_rgb(135, 157, 181)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("NATIVE PROJECT  ·  LIVE SCENE").small().strong().color(Color32::from_rgb(73, 220, 207)));
                    });
                });
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.strong(egui::RichText::new("EDIT").color(Color32::from_rgb(73, 220, 207)));
                if ui.button("↶ Undo").clicked() { self.undo(); }
                if ui.button("↷ Redo").clicked() { self.redo(); }
                ui.separator();
                ui.strong(egui::RichText::new("ADD").color(Color32::from_rgb(255, 174, 76)));
                if ui.button("+ Cube").clicked() { self.add_cube(); }
                if ui.button("+ Plane").clicked() { self.add_plane(); }
                if ui.button("+ Cylinder").clicked() { self.add_cylinder(); }
                if ui.button("+ Sphere").clicked() { self.add_sphere(); }
                if ui.button("Delete").clicked() { self.delete_selected(); }
                ui.separator();
                ui.strong(egui::RichText::new("MODE").color(Color32::from_rgb(73, 220, 207)));
                if ui.selectable_label(self.selection_mode == SelectionMode::Object, "Object").clicked() { self.selection_mode = SelectionMode::Object; }
                if ui.selectable_label(self.selection_mode == SelectionMode::Vertex, "Vertex").clicked() { self.selection_mode = SelectionMode::Vertex; }
                if ui.selectable_label(self.selection_mode == SelectionMode::Edge, "Edge").clicked() { self.selection_mode = SelectionMode::Edge; }
                if ui.selectable_label(self.selection_mode == SelectionMode::Face, "Face").clicked() { self.selection_mode = SelectionMode::Face; }
                if self.selection_mode == SelectionMode::Vertex {
                    ui.separator();
                    if ui.selectable_label(self.vertex_axis.is_none(), "Free").clicked() { self.vertex_axis = None; }
                    if ui.selectable_label(self.vertex_axis == Some(0), "X").clicked() { self.vertex_axis = Some(0); }
                    if ui.selectable_label(self.vertex_axis == Some(1), "Y").clicked() { self.vertex_axis = Some(1); }
                    if ui.selectable_label(self.vertex_axis == Some(2), "Z").clicked() { self.vertex_axis = Some(2); }
                }
                ui.separator();
                ui.strong(egui::RichText::new("VIEW").color(Color32::from_rgb(255, 174, 76)));
                if ui.button("Front").clicked() { self.camera = OrbitCamera { yaw: 0.0, pitch: 0.0, ..self.camera }; }
                if ui.button("Top").clicked() { self.camera = OrbitCamera { yaw: 0.0, pitch: 1.45, ..self.camera }; }
                if ui.button("Reset").clicked() { self.camera = OrbitCamera::default(); }
                ui.separator();
                if ui.button("Outliner").clicked() { self.show_scene_panel = !self.show_scene_panel; }
                if ui.button("Inspector").clicked() { self.show_properties_panel = !self.show_properties_panel; }
                if ui.button("Open").clicked() { self.pending_project_file_action = Some(ProjectFileAction::Open); }
                if ui.button("Save").clicked() { self.pending_project_file_action = Some(ProjectFileAction::Save); }
                if ui.button("JSON").clicked() { self.show_project_panel = !self.show_project_panel; }
            });
            self.mcp_bridge.show(ui);
            ui.separator();

            let area = ui.available_size();
            let compact = area.x < 700.0;
            let show_scene = !compact || self.show_scene_panel;
            let show_properties = !compact || self.show_properties_panel;
            let left_width = if compact { 142.0 } else { 190.0 };
            let right_width = if compact { 170.0 } else { 230.0 };
            let center_width = (area.x
                - if show_scene { left_width } else { 0.0 }
                - if show_properties { right_width } else { 0.0 }
                - 16.0).max(100.0);

            ui.horizontal(|ui| {
                if show_scene {
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_width, area.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.heading(egui::RichText::new("OUTLINER").strong().color(Color32::from_rgb(73, 220, 207)));
                            ui.separator();
                            let objects: Vec<(u64, String)> = self.scene.objects()
                                .iter()
                                .map(|object| (object.id, object.name.clone()))
                                .collect();
                            for (id, name) in objects {
                                if ui.selectable_label(self.selected_object == Some(id), name).clicked() {
                                    self.selected_object = Some(id);
                                }
                            }
                        },
                    );
                }

                ui.allocate_ui_with_layout(
                    Vec2::new(center_width, area.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let (viewport, response) = ui.allocate_exact_size(ui.available_size(), Sense::drag());
                        let painter = ui.painter_at(viewport);
                        painter.rect_filled(viewport, 0.0, Color32::from_rgb(9, 15, 27));
                        draw_grid(&painter, viewport);
                        self.draw_scene(&painter, viewport);
                        self.draw_vertex_handles(&painter, viewport);

                        if response.drag_started() && self.selection_mode == SelectionMode::Vertex {
                            if let Some(position) = response.interact_pointer_pos() {
                                if let Some((id, vertex)) = self.pick_vertex(viewport, position) {
                                    if let Some(object) = self.scene.object(id) {
                                        if let Some(&local_position) = object.mesh.vertices.get(vertex) {
                                            self.selected_object = Some(id);
                                            self.selected_vertex = vertex;
                                            self.vertex_drag = Some((id, vertex, position, local_position));
                                            self.status = format!("Dragging vertex {vertex} · Front view recommended");
                                        }
                                    }
                                }
                            }
                        }
                        if response.dragged() {
                            if let (Some((id, vertex, start_pointer, start_local)), Some(pointer)) =
                                (self.vertex_drag, response.interact_pointer_pos())
                            {
                                let delta = pointer - start_pointer;
                                let position = if let Some(axis_index) = self.vertex_axis {
                                    let axis = match axis_index {
                                        0 => Vec3::new(1.0, 0.0, 0.0),
                                        1 => Vec3::new(0.0, 1.0, 0.0),
                                        _ => Vec3::new(0.0, 0.0, 1.0),
                                    };
                                    let transform = self.scene.object(id).map(|object| object.transform);
                                    if let Some(transform) = transform {
                                        let origin = transform.transform_point(Vec3::ZERO);
                                        let endpoint = transform.transform_point(axis);
                                        match (self.project_point(viewport, origin), self.project_point(viewport, endpoint)) {
                                            (Some((screen_origin, _)), Some((screen_endpoint, _))) => {
                                                let screen_axis = screen_endpoint - screen_origin;
                                                if let Some(amount) = projected_axis_amount(screen_axis, delta) {
                                                    start_local + axis * amount
                                                } else { start_local }
                                            }
                                            _ => start_local,
                                        }
                                    } else { start_local }
                                } else {
                                    let units_per_pixel = self.camera.distance
                                        / viewport.height().min(viewport.width()).max(1.0) * 1.8;
                                    start_local + Vec3::new(delta.x * units_per_pixel, -delta.y * units_per_pixel, 0.0)
                                };
                                if let Some(object) = self.scene.object_mut(id) {
                                    if object.mesh.set_vertex_position(vertex, position).is_ok() {
                                        self.status = format!("Moving vertex {vertex}");
                                    }
                                }
                            } else if self.selection_mode != SelectionMode::Vertex {
                                let delta = ui.ctx().input(|input| input.pointer.delta());
                                self.camera.yaw += delta.x * 0.008;
                                self.camera.pitch = (self.camera.pitch + delta.y * 0.008).clamp(-1.45, 1.45);
                            }
                        }
                        if response.drag_stopped() {
                            if self.vertex_drag.take().is_some() {
                                self.record_history();
                                self.status = "Vertex moved · Undo available".to_owned();
                            }
                        }
                        if response.clicked() {
                            if let Some(position) = response.interact_pointer_pos() {
                                match self.selection_mode {
                                    SelectionMode::Object => {
                                        if let Some(id) = self.pick_object(viewport, position) {
                                            self.selected_object = Some(id);
                                            self.status = format!("Selected object {id}");
                                        }
                                    }
                                    SelectionMode::Face => {
                                        if let Some((id, face)) = self.pick_face(viewport, position) {
                                            self.selected_object = Some(id);
                                            self.selected_face = face;
                                            self.status = format!("Selected face {face} on object {id}");
                                        }
                                    }
                                    SelectionMode::Vertex => {
                                        if let Some((id, vertex)) = self.pick_vertex(viewport, position) {
                                            self.selected_object = Some(id);
                                            self.selected_vertex = vertex;
                                            self.status = format!("Selected vertex {vertex} on object {id}");
                                        }
                                    }
                                    SelectionMode::Edge => {
                                        if let Some((id, edge)) = self.pick_edge(viewport, position) {
                                            self.selected_object = Some(id);
                                            self.selected_edge = edge;
                                            self.status = format!("Selected edge {edge} on object {id}");
                                        }
                                    }
                                }
                            }
                        }
                        let scroll = ui.ctx().input(|input| input.smooth_scroll_delta.y);
                        if response.hovered() && scroll.abs() > 0.0 {
                            self.camera.distance = (self.camera.distance * (-scroll * 0.001).exp()).clamp(2.0, 80.0);
                        }

                        painter.text(
                            viewport.left_top() + Vec2::new(14.0, 14.0),
                            egui::Align2::LEFT_TOP,
                            match self.selection_mode { SelectionMode::Object => "OBJECT MODE", SelectionMode::Vertex => "VERTEX SELECT MODE", SelectionMode::Edge => "EDGE SELECT MODE", SelectionMode::Face => "FACE SELECT MODE" },
                            egui::FontId::proportional(12.0),
                            Color32::from_rgb(190, 197, 211),
                        );
                        painter.text(
                            viewport.left_bottom() + Vec2::new(14.0, -14.0),
                            egui::Align2::LEFT_BOTTOM,
                            "Drag: Orbit  ·  Scroll: Zoom",
                            egui::FontId::proportional(11.0),
                            Color32::from_rgb(145, 153, 170),
                        );
                    },
                );

                if show_properties {
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_width, area.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.heading(egui::RichText::new("INSPECTOR").strong().color(Color32::from_rgb(73, 220, 207)));
                            ui.separator();
                            if let Some(id) = self.selected_object {
                                let mut face_count = 0;
                                let mut vertex_edit = None;
                                let mut transform_changed = false;
                                if let Some(object) = self.scene.object_mut(id) {
                                    ui.label(&object.name);
                                    transform_changed = transform_controls(ui, &mut object.transform);
                                    ui.separator();
                                    let vertex_count = object.mesh.vertices.len();
                                    ui.label(format!("Vertices: {vertex_count}"));
                                    face_count = object.mesh.faces.len();
                                    ui.label(format!("Faces: {face_count}"));
                                    ui.separator();
                                    ui.label("Edit Mode · Vertex");
                                    ui.add(DragValue::new(&mut self.selected_vertex)
                                        .range(0..=vertex_count.saturating_sub(1)).prefix("Vertex "));
                                    if let Some(mut vertex) = object.mesh.vertices.get(self.selected_vertex).copied() {
                                        ui.label("Local Position");
                                        let mut changed = false;
                                        changed |= ui.add(DragValue::new(&mut vertex.x).speed(0.05).prefix("X ")).changed();
                                        changed |= ui.add(DragValue::new(&mut vertex.y).speed(0.05).prefix("Y ")).changed();
                                        changed |= ui.add(DragValue::new(&mut vertex.z).speed(0.05).prefix("Z ")).changed();
                                        if changed {
                                            vertex_edit = Some(vertex);
                                        }
                                    }
                                } else {
                                    ui.label("No object selected");
                                }
                                if transform_changed {
                                    self.record_history();
                                }
                                if let Some(position) = vertex_edit {
                                    self.set_selected_vertex_position(position);
                                }
                                ui.separator();
                                ui.label("Edit Mode · Edge");
                                ui.label(format!("Selected edge: {}", self.selected_edge));
                                ui.add(DragValue::new(&mut self.edge_delta.x).speed(0.05).prefix("Move X "));
                                ui.add(DragValue::new(&mut self.edge_delta.y).speed(0.05).prefix("Move Y "));
                                ui.add(DragValue::new(&mut self.edge_delta.z).speed(0.05).prefix("Move Z "));
                                if ui.button("Move Selected Edge").clicked() {
                                    self.translate_selected_edge(self.edge_delta);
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
                                ui.add(DragValue::new(&mut self.inset_thickness).range(0.01..=0.95).speed(0.01).prefix("Inset "));
                                if ui.button("Inset Face").clicked() {
                                    self.inset_selected_face();
                                }
                                if ui.button("Delete Face").clicked() {
                                    self.delete_selected_face();
                                }
                            } else {
                                ui.label("No object selected");
                            }
                        },
                    );
                }
            });

            if self.show_project_panel {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.heading("Project Transfer");
                    if ui.button("Export Current Scene").clicked() {
                        self.pending_project_file_action = Some(ProjectFileAction::ExportGlb);
                    }
                    if ui.button("Prepare Project JSON").clicked() { self.export_project_to_buffer(); }
                    if ui.button("Import JSON").clicked() {
                        self.import_project_from_buffer();
                    }
                });
                ui.add_sized(
                    Vec2::new(ui.available_width(), 132.0),
                    egui::TextEdit::multiline(&mut self.project_json_buffer)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("Versioned radinBLENDER project JSON…"),
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("radinBLENDER").strong().color(Color32::from_rgb(73, 220, 207)));
                ui.separator();
                ui.label(&self.status);
            });
        });
    }

    fn project_point(&self, rect: Rect, point: Vec3) -> Option<(Pos2, f32)> {
        let cp = self.camera.pitch.cos();
        let offset = Vec3::new(self.camera.yaw.sin() * cp, self.camera.pitch.sin(), self.camera.yaw.cos() * cp) * self.camera.distance;
        let camera_position = self.camera.target + offset;
        let forward = (self.camera.target - camera_position).normalized().unwrap_or(Vec3::new(0.0, 0.0, -1.0));
        let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalized().unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        let up = right.cross(forward).normalized().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let relative = point - camera_position;
        let x = relative.dot(right); let y = relative.dot(up); let z = relative.dot(forward);
        if z <= 0.05 { return None; }
        let scale = rect.height().min(rect.width()) * 0.5 / (self.camera.fov.to_radians()*0.5).tan() / z;
        Some((Pos2::new(rect.center().x + x * scale, rect.center().y - y * scale), z))
    }

    fn pick_vertex(&self, rect: Rect, cursor: Pos2) -> Option<(u64, usize)> {
        let mut nearest: Option<(u64, usize, f32, f32)> = None;
        for object in self.scene.objects() {
            if !self.object_visuals.get(&object.id).copied().unwrap_or_default().visible { continue; }
            for (index, point) in object.mesh.transformed_vertices(object.transform).iter().enumerate() {
                if let Some((screen, depth)) = self.project_point(rect, *point) {
                    let distance = screen.distance(cursor);
                    if distance <= 16.0 && nearest.is_none_or(|(_, _, old_distance, old_depth)| distance < old_distance || (distance == old_distance && depth < old_depth)) {
                        nearest = Some((object.id, index, distance, depth));
                    }
                }
            }
        }
        nearest.map(|(id, index, _, _)| (id, index))
    }

    fn pick_edge(&self, rect: Rect, cursor: Pos2) -> Option<(u64, usize)> {
        let mut nearest: Option<(u64, usize, f32, f32)> = None;
        for object in self.scene.objects() {
            if !self.object_visuals.get(&object.id).copied().unwrap_or_default().visible { continue; }
            let world = object.mesh.transformed_vertices(object.transform);
            let mut edges = std::collections::BTreeSet::new();
            for face in &object.mesh.faces {
                for i in 0..face.len() {
                    let a = face[i]; let b = face[(i + 1) % face.len()];
                    edges.insert((a.min(b), a.max(b)));
                }
            }
            for (edge_index, (a, b)) in edges.into_iter().enumerate() {
                let (Some((pa, za)), Some((pb, zb))) = (self.project_point(rect, world[a]), self.project_point(rect, world[b])) else { continue; };
                let segment = pb - pa;
                let length_sq = segment.length_sq();
                let t = if length_sq > 0.0001 { ((cursor - pa).dot(segment) / length_sq).clamp(0.0, 1.0) } else { 0.0 };
                let distance = cursor.distance(pa + segment * t);
                let depth = za + (zb - za) * t;
                if distance <= 12.0 && nearest.is_none_or(|(_, _, old_distance, old_depth)| distance < old_distance || (distance == old_distance && depth < old_depth)) {
                    nearest = Some((object.id, edge_index, distance, depth));
                }
            }
        }
        nearest.map(|(id, index, _, _)| (id, index))
    }

    /// Select the nearest visible mesh face under a viewport tap/click.
    fn pick_face(&self, rect: Rect, cursor: Pos2) -> Option<(u64, usize)> {
        let target = self.camera.target;
        let cp = self.camera.pitch.cos();
        let camera_offset = Vec3::new(self.camera.yaw.sin() * cp, self.camera.pitch.sin(), self.camera.yaw.cos() * cp) * self.camera.distance;
        let camera_position = target + camera_offset;
        let forward = (target - camera_position).normalized().unwrap_or(Vec3::new(0.0, 0.0, -1.0));
        let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalized().unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        let up = right.cross(forward).normalized().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let focal = rect.height().min(rect.width()) * 0.5 / (self.camera.fov.to_radians()*0.5).tan();
        let mut nearest: Option<(u64, usize, f32)> = None;
        for object in self.scene.objects() {
            if !self.object_visuals.get(&object.id).copied().unwrap_or_default().visible { continue; }
            let world = object.mesh.transformed_vertices(object.transform);
            let projected: Vec<Option<(Pos2, f32)>> = world.iter().map(|point| {
                let relative = *point - camera_position;
                let x = relative.dot(right); let y = relative.dot(up); let z = relative.dot(forward);
                if z <= 0.05 { return None; }
                let scale = focal / z;
                Some((Pos2::new(rect.center().x + x * scale, rect.center().y - y * scale), z))
            }).collect();
            for (face_index, face) in object.mesh.faces.iter().enumerate() {
                let Some(points) = face.iter().map(|&index| projected.get(index).and_then(|point| *point)).collect::<Option<Vec<_>>>() else { continue; };
                let polygon: Vec<Pos2> = points.iter().map(|point| point.0).collect();
                if point_in_polygon(cursor, &polygon) {
                    let depth = points.iter().map(|point| point.1).sum::<f32>() / points.len() as f32;
                    if nearest.is_none_or(|(_, _, current_depth)| depth < current_depth) { nearest = Some((object.id, face_index, depth)); }
                }
            }
        }
        nearest.map(|(id, face, _)| (id, face))
    }

    /// Select the nearest visible mesh under a viewport tap/click.
    fn pick_object(&self, rect: Rect, cursor: Pos2) -> Option<u64> {
        let target = self.camera.target;
        let cp = self.camera.pitch.cos();
        let camera_offset = Vec3::new(
            self.camera.yaw.sin() * cp,
            self.camera.pitch.sin(),
            self.camera.yaw.cos() * cp,
        ) * self.camera.distance;
        let camera_position = target + camera_offset;
        let forward = (target - camera_position).normalized()
            .unwrap_or(Vec3::new(0.0, 0.0, -1.0));
        let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalized()
            .unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        let up = right.cross(forward).normalized()
            .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let focal = rect.height().min(rect.width()) * 0.5 / (self.camera.fov.to_radians() * 0.5).tan();
        let mut nearest: Option<(u64, f32)> = None;

        for object in self.scene.objects() {
            if !self.object_visuals.get(&object.id).copied().unwrap_or_default().visible { continue; }
            let world = object.mesh.transformed_vertices(object.transform);
            let projected: Vec<Option<(Pos2, f32)>> = world.iter().map(|point| {
                let relative = *point - camera_position;
                let x = relative.dot(right);
                let y = relative.dot(up);
                let z = relative.dot(forward);
                if z <= 0.05 { return None; }
                let scale = focal / z;
                Some((Pos2::new(rect.center().x + x * scale, rect.center().y - y * scale), z))
            }).collect();

            for face in &object.mesh.faces {
                let Some(points) = face.iter()
                    .map(|&index| projected.get(index).and_then(|point| *point))
                    .collect::<Option<Vec<_>>>()
                else { continue; };
                let polygon: Vec<Pos2> = points.iter().map(|point| point.0).collect();
                if point_in_polygon(cursor, &polygon) {
                    let depth = points.iter().map(|point| point.1).sum::<f32>() / points.len() as f32;
                    if nearest.is_none_or(|(_, current_depth)| depth < current_depth) {
                        nearest = Some((object.id, depth));
                    }
                }
            }
        }
        nearest.map(|(id, _)| id)
    }

    fn draw_vertex_handles(&self, painter: &egui::Painter, rect: Rect) {
        if self.selection_mode != SelectionMode::Vertex {
            return;
        }
        let Some(id) = self.selected_object else { return; };
        let Some(object) = self.scene.object(id) else { return; };
        let world = object.mesh.transformed_vertices(object.transform);
        for (index, point) in world.iter().enumerate() {
            let Some((screen, _depth)) = self.project_point(rect, *point) else { continue; };
            let selected = index == self.selected_vertex;
            let radius = if selected { 7.0 } else { 5.0 };
            let fill = if selected {
                Color32::from_rgb(255, 170, 45)
            } else {
                Color32::from_rgb(235, 242, 255)
            };
            painter.circle_filled(screen, radius, fill);
            painter.circle_stroke(
                screen,
                radius,
                Stroke::new(1.5, Color32::from_rgb(25, 30, 40)),
            );
            if selected {
                painter.circle_stroke(
                    screen,
                    radius + 3.0,
                    Stroke::new(1.5, Color32::from_rgb(255, 210, 105)),
                );
            }
        }
    }

    fn draw_scene(&self, painter: &egui::Painter, rect: Rect) {
        let target = Vec3::ZERO;
        let cp = self.camera.pitch.cos();
        let camera_offset = Vec3::new(
            self.camera.yaw.sin() * cp,
            self.camera.pitch.sin(),
            self.camera.yaw.cos() * cp,
        ) * self.camera.distance;
        let camera_position = target + camera_offset;
        let forward = (target - camera_position).normalized().unwrap_or(Vec3::new(0.0, 0.0, -1.0));
        let right = forward.cross(Vec3::new(0.0, 1.0, 0.0)).normalized().unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        let up = right.cross(forward).normalized().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let focal = rect.height().min(rect.width()) * 0.9;

        for object in self.scene.objects() {
            let world = object.mesh.transformed_vertices(object.transform);
            let projected: Vec<Option<(Pos2, f32)>> = world.iter().map(|point| {
                let relative = *point - camera_position;
                let x = relative.dot(right);
                let y = relative.dot(up);
                let z = relative.dot(forward);
                if z <= 0.05 { return None; }
                let scale = focal / z;
                Some((Pos2::new(rect.center().x + x * scale, rect.center().y - y * scale), z))
            }).collect();

            let mut faces: Vec<(f32, usize, Vec<Pos2>, Vec3)> = Vec::new();
            for (face_index, face) in object.mesh.faces.iter().enumerate() {
                let points: Option<Vec<Pos2>> = face.iter().map(|&index| projected.get(index).and_then(|v| *v).map(|v| v.0)).collect();
                let Some(points) = points else { continue; };
                let depth = face.iter().filter_map(|&index| projected.get(index).and_then(|v| *v).map(|v| v.1)).sum::<f32>() / face.len() as f32;
                let normal = face.get(0..3).and_then(|indices| {
                    let a = *world.get(indices[0])?;
                    let b = *world.get(indices[1])?;
                    let c = *world.get(indices[2])?;
                    (b - a).cross(c - a).normalized()
                }).unwrap_or(Vec3::new(0.0, 1.0, 0.0));
                faces.push((depth, face_index, points, normal));
            }
            faces.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_depth, face_index, points, normal) in faces {
                let visual=self.object_visuals.get(&object.id).copied().unwrap_or_default();
                let light_dir=self.key_position.normalized().unwrap_or(Vec3::new(0.35,0.8,0.45));
                let diffuse=normal.dot(light_dir).max(0.0)*self.key_intensity;
                let illumination=(self.ambient_intensity+diffuse*0.72).clamp(0.08,2.0);
                let tint=visual.color;
                let key=self.key_color;
                let shade_color=Color32::from_rgba_unmultiplied((tint.r() as f32*illumination*(0.5+key.r() as f32/510.0)).clamp(0.0,255.0) as u8,(tint.g() as f32*illumination*(0.5+key.g() as f32/510.0)).clamp(0.0,255.0) as u8,(tint.b() as f32*illumination*(0.5+key.b() as f32/510.0)).clamp(0.0,255.0) as u8,(visual.opacity*255.0).clamp(0.0,255.0) as u8);
                let shade=(70.0+diffuse*65.0+self.ambient_intensity*65.0).clamp(25.0,220.0) as u8;
                let selected = self.selected_object == Some(object.id);
                let face_selected = selected && self.selection_mode == SelectionMode::Face && face_index == self.selected_face;
                let fill = if face_selected {
                    Color32::from_rgb(245, 145, 45)
                } else if selected {
                    Color32::from_rgb(shade.saturating_add(12), shade.saturating_add(18), shade.saturating_add(34))
                } else { shade_color };
                let stroke = if face_selected {
                    Stroke::new(2.5, Color32::from_rgb(255, 205, 95))
                } else if selected {
                    Stroke::new(1.8, Color32::from_rgb(100, 175, 255))
                } else {
                    Stroke::new(1.0, Color32::from_rgb(35, 40, 50))
                };
                painter.add(Shape::convex_polygon(points, fill, stroke));
            }
        }
    }
}


fn parse_hex_color(value:&str)->Option<Color32>{ let h=value.strip_prefix('#')?; if h.len()!=6{return None;} Some(Color32::from_rgb(u8::from_str_radix(&h[0..2],16).ok()?,u8::from_str_radix(&h[2..4],16).ok()?,u8::from_str_radix(&h[4..6],16).ok()?)) }

fn json_vec3(value: &Value) -> Option<Vec3> {
    let values = value.as_array()?;
    if values.len() != 3 { return None; }
    let x = values[0].as_f64()? as f32;
    let y = values[1].as_f64()? as f32;
    let z = values[2].as_f64()? as f32;
    let vector = Vec3::new(x, y, z);
    vector.is_finite().then_some(vector)
}

/// Convert a pointer delta into a scalar movement along a projected 3D axis.
/// Returns None for a degenerate projection or non-finite input.
fn projected_axis_amount(screen_axis: Vec2, pointer_delta: Vec2) -> Option<f32> {
    let length_sq = screen_axis.length_sq();
    if !length_sq.is_finite()
        || length_sq <= 0.0001
        || !screen_axis.x.is_finite()
        || !screen_axis.y.is_finite()
        || !pointer_delta.x.is_finite()
        || !pointer_delta.y.is_finite()
    {
        return None;
    }
    let amount = pointer_delta.dot(screen_axis) / length_sq;
    amount.is_finite().then_some(amount)
}

fn point_in_polygon(point: Pos2, polygon: &[Pos2]) -> bool {
    if polygon.len() < 3 { return false; }
    let mut inside = false;
    let mut previous = polygon.len() - 1;
    for current in 0..polygon.len() {
        let a = polygon[current];
        let b = polygon[previous];
        let crosses = (a.y > point.y) != (b.y > point.y);
        if crosses {
            let denominator = b.y - a.y;
            if denominator.abs() > f32::EPSILON {
                let intersection_x = (b.x - a.x) * (point.y - a.y) / denominator + a.x;
                if point.x < intersection_x { inside = !inside; }
            }
        }
        previous = current;
    }
    inside
}

fn draw_grid(painter: &egui::Painter, rect: Rect) {
    let center = rect.center();
    let spacing = 32.0;
    let stroke = Stroke::new(1.0, Color32::from_rgb(31, 43, 62));
    let mut x = center.x % spacing;
    while x < rect.right() {
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], stroke);
        x += spacing;
    }
    let mut y = center.y % spacing;
    while y < rect.bottom() {
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], stroke);
        y += spacing;
    }
    painter.line_segment([Pos2::new(rect.left(), center.y), Pos2::new(rect.right(), center.y)], Stroke::new(1.2, Color32::from_rgb(145, 83, 75)));
    painter.line_segment([Pos2::new(center.x, rect.top()), Pos2::new(center.x, rect.bottom())], Stroke::new(1.2, Color32::from_rgb(55, 145, 130)));
}

fn transform_controls(ui: &mut egui::Ui, transform: &mut Transform) -> bool {
    let mut changed = false;
    ui.collapsing("Location", |ui| {
        changed |= ui.add(DragValue::new(&mut transform.translation.x).speed(0.1).prefix("X ")).changed();
        changed |= ui.add(DragValue::new(&mut transform.translation.y).speed(0.1).prefix("Y ")).changed();
        changed |= ui.add(DragValue::new(&mut transform.translation.z).speed(0.1).prefix("Z ")).changed();
    });
    ui.collapsing("Rotation (radians)", |ui| {
        changed |= ui.add(DragValue::new(&mut transform.rotation_euler.x).speed(0.01).prefix("X ")).changed();
        changed |= ui.add(DragValue::new(&mut transform.rotation_euler.y).speed(0.01).prefix("Y ")).changed();
        changed |= ui.add(DragValue::new(&mut transform.rotation_euler.z).speed(0.01).prefix("Z ")).changed();
    });
    ui.collapsing("Scale", |ui| {
        changed |= ui.add(DragValue::new(&mut transform.scale.x).speed(0.05).prefix("X ")).changed();
        changed |= ui.add(DragValue::new(&mut transform.scale.y).speed(0.05).prefix("Y ")).changed();
        changed |= ui.add(DragValue::new(&mut transform.scale.z).speed(0.05).prefix("Z ")).changed();
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_axis_drag_uses_pointer_component_along_axis() {
        let axis = Vec2::new(0.0, 20.0);
        assert!((projected_axis_amount(axis, Vec2::new(7.0, 10.0)).unwrap() - 0.5).abs() < 1e-6);
        assert!(projected_axis_amount(axis, Vec2::new(7.0, 0.0)).unwrap().abs() < 1e-6);
        assert!((projected_axis_amount(Vec2::new(10.0, 0.0), Vec2::new(-5.0, 8.0)).unwrap() + 0.5).abs() < 1e-6);
    }

    #[test]
    fn projected_axis_drag_rejects_degenerate_and_non_finite_inputs() {
        assert!(projected_axis_amount(Vec2::ZERO, Vec2::ONE).is_none());
        assert!(projected_axis_amount(Vec2::new(f32::NAN, 1.0), Vec2::ONE).is_none());
        assert!(projected_axis_amount(Vec2::ONE, Vec2::new(1.0, f32::INFINITY)).is_none());
    }

    #[test]
    fn project_file_action_is_consumed_only_once() {
        let mut workspace = BlenderWorkspace::default();
        workspace.pending_project_file_action = Some(ProjectFileAction::Save);
        assert_eq!(workspace.take_project_file_action(), Some(ProjectFileAction::Save));
        assert_eq!(workspace.take_project_file_action(), None);
    }

    #[test]
    fn workspace_starts_with_an_editable_cube() {
        let workspace = BlenderWorkspace::default();
        assert_eq!(workspace.scene().objects().len(), 1);
        assert!(workspace.selected_object().is_some());
        assert_eq!(workspace.scene().objects()[0].mesh.vertices.len(), 8);
    }

    #[test]
    fn primitive_buttons_create_real_mesh_objects() {
        let mut workspace = BlenderWorkspace::default();
        workspace.add_plane();
        workspace.add_cylinder();
        workspace.add_sphere();
        assert_eq!(workspace.scene().objects().len(), 4);
        assert_eq!(workspace.scene().objects()[1].mesh.faces.len(), 1);
        assert_eq!(workspace.scene().objects()[2].mesh.faces.len(), 26);
        assert_eq!(workspace.scene().objects()[3].mesh.faces.len(), 288);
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


    #[test]
    fn delete_face_command_is_undoable() {
        let mut workspace = BlenderWorkspace::default();
        let id = workspace.selected_object().unwrap();
        workspace.delete_selected_face();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.faces.len(), 5);
        workspace.undo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.faces.len(), 6);
        workspace.redo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.faces.len(), 5);
    }

    #[test]
    fn inset_command_changes_mesh_and_is_undoable() {
        let mut workspace = BlenderWorkspace::default();
        let id = workspace.selected_object().unwrap();
        workspace.inset_selected_face();
        let mesh = &workspace.scene().object(id).unwrap().mesh;
        assert_eq!(mesh.vertices.len(), 12);
        assert_eq!(mesh.faces.len(), 10);
        workspace.undo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.vertices.len(), 8);
        workspace.redo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.vertices.len(), 12);
    }

    #[test]
    fn selected_edge_translation_is_undoable_and_redoable() {
        let mut workspace = BlenderWorkspace::default();
        let id = workspace.selected_object().unwrap();
        let before = workspace.scene().object(id).unwrap().mesh.vertices.clone();
        workspace.translate_selected_edge(Vec3::new(0.0, 0.5, 0.0));
        let moved = workspace.scene().object(id).unwrap().mesh.vertices.clone();
        assert_ne!(moved, before);
        workspace.undo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.vertices, before);
        workspace.redo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.vertices, moved);
    }

    #[test]
    fn undo_and_redo_restore_scene_snapshots() {
        let mut workspace = BlenderWorkspace::default();
        workspace.add_cube();
        assert_eq!(workspace.scene().objects().len(), 2);
        workspace.undo();
        assert_eq!(workspace.scene().objects().len(), 1);
        workspace.redo();
        assert_eq!(workspace.scene().objects().len(), 2);
    }

    #[test]
    fn new_edit_after_undo_discards_redo_branch() {
        let mut workspace = BlenderWorkspace::default();
        workspace.add_cube();
        workspace.undo();
        workspace.add_cube();
        workspace.redo();
        assert_eq!(workspace.scene().objects().len(), 2);
    }

    #[test]
    fn polygon_hit_test_selects_points_inside_faces() {
        let polygon = [
            Pos2::new(0.0, 0.0),
            Pos2::new(10.0, 0.0),
            Pos2::new(10.0, 10.0),
            Pos2::new(0.0, 10.0),
        ];
        assert!(point_in_polygon(Pos2::new(5.0, 5.0), &polygon));
        assert!(!point_in_polygon(Pos2::new(15.0, 5.0), &polygon));
        assert!(!point_in_polygon(Pos2::new(5.0, 5.0), &[]));
    }

    #[test]
    fn camera_zoom_is_initialized_to_a_safe_distance() {
        let camera = OrbitCamera::default();
        assert!(camera.distance >= 2.0);
        assert!(camera.pitch.abs() < 1.5);
    }
    #[test]
    fn editor_project_save_load_round_trip() {
        let mut workspace = BlenderWorkspace::default();
        workspace.extrude_selected_face();
        let json = workspace.save_project_json().unwrap();

        let mut restored = BlenderWorkspace::default();
        restored.add_cube();
        restored.load_project_json(&json).unwrap();

        assert_eq!(restored.scene(), workspace.scene());
        assert_eq!(restored.scene().objects()[0].mesh.faces.len(), 11);
        assert!(restored.selected_object().is_some());
    }

    #[test]
    fn transform_edits_are_undoable() {
        let mut workspace = BlenderWorkspace::default();
        let id = workspace.selected_object().unwrap();
        workspace.scene.object_mut(id).unwrap().transform.translation = Vec3::new(4.0, 0.0, 0.0);
        workspace.record_history();
        workspace.undo();
        assert_eq!(workspace.scene().object(id).unwrap().transform.translation, Vec3::ZERO);
        workspace.redo();
        assert_eq!(workspace.scene().object(id).unwrap().transform.translation, Vec3::new(4.0, 0.0, 0.0));
    }

    #[test]
    fn vertex_edit_is_undoable_and_redoable() {
        let mut workspace = BlenderWorkspace::default();
        workspace.set_selected_vertex_position(Vec3::new(-2.0, -1.0, -1.0));
        let id = workspace.selected_object().unwrap();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.vertices[0], Vec3::new(-2.0, -1.0, -1.0));
        workspace.undo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.vertices[0], Vec3::new(-1.0, -1.0, -1.0));
        workspace.redo();
        assert_eq!(workspace.scene().object(id).unwrap().mesh.vertices[0], Vec3::new(-2.0, -1.0, -1.0));
    }

    #[test]
    fn project_transfer_buffer_exports_and_imports_scene() {
        let mut workspace = BlenderWorkspace::default();
        workspace.add_sphere();
        workspace.export_project_to_buffer();
        assert!(workspace.project_json_buffer.contains("format"));
        let mut restored = BlenderWorkspace::default();
        restored.project_json_buffer = workspace.project_json_buffer.clone();
        restored.import_project_from_buffer();
        assert_eq!(restored.scene(), workspace.scene());
        assert_eq!(restored.scene().objects().len(), 2);
    }

    #[test]
    fn invalid_transfer_buffer_keeps_current_scene_intact() {
        let mut workspace = BlenderWorkspace::default();
        let before = workspace.scene().clone();
        workspace.project_json_buffer = "{broken".to_owned();
        workspace.import_project_from_buffer();
        assert_eq!(workspace.scene(), &before);
        assert!(workspace.status().contains("JSON") || workspace.status().contains("json"));
    }

    #[test]
    fn invalid_project_does_not_replace_current_scene() {
        let mut workspace = BlenderWorkspace::default();
        let before = workspace.scene().clone();
        assert!(workspace.load_project_json("{not-json").is_err());
        assert_eq!(workspace.scene(), &before);
    }

    #[test]
    fn mcp_material_command_changes_viewport_material_state() {
        let mut workspace=BlenderWorkspace::default();
        let command=json!({"type":"scene_command","action":"set_material","object_name":"Cube","color":"#12abef","roughness":0.2,"metalness":0.8,"opacity":0.6});
        let (ok,_)=workspace.execute_mcp_command(&command);
        assert!(ok);
        let id=workspace.selected_object().unwrap();
        let visual=workspace.object_visuals.get(&id).copied().unwrap();
        assert_eq!(visual.color,Color32::from_rgb(0x12,0xab,0xef));
        assert!((visual.roughness-0.2).abs()<0.001);
        assert!((visual.metalness-0.8).abs()<0.001);
        assert!((visual.opacity-0.6).abs()<0.001);
    }

    #[test]
    fn mcp_visibility_command_changes_render_visibility() {
        let mut workspace=BlenderWorkspace::default();
        let command=json!({"type":"scene_command","action":"set_visibility","object_name":"Cube","visible":false});
        let (ok,_)=workspace.execute_mcp_command(&command);
        assert!(ok);
        let id=workspace.selected_object().unwrap();
        assert!(!workspace.object_visuals.get(&id).copied().unwrap().visible);
    }

    #[test]
    fn mcp_lighting_command_validates_and_updates_light_state() {
        let mut workspace=BlenderWorkspace::default();
        let command=json!({"type":"scene_command","action":"set_lighting","ambient_intensity":1.2,"key_intensity":2.5,"key_color":"#ffaa33","key_position":[1.0,2.0,3.0]});
        let (ok,_)=workspace.execute_mcp_command(&command);
        assert!(ok);
        assert!((workspace.ambient_intensity-1.2).abs()<0.001);
        assert!((workspace.key_intensity-2.5).abs()<0.001);
        assert_eq!(workspace.key_color,Color32::from_rgb(255,170,51));
        let bad=json!({"type":"scene_command","action":"set_lighting","ambient_intensity":99.0});
        assert!(!workspace.execute_mcp_command(&bad).0);
    }

    #[test]
    fn mcp_invalid_material_does_not_change_visual() {
        let mut workspace=BlenderWorkspace::default();
        let before=workspace.object_visuals.get(&workspace.selected_object().unwrap()).copied().unwrap_or_default();
        let command=json!({"type":"scene_command","action":"set_material","object_name":"Cube","color":"not-a-color"});
        assert!(!workspace.execute_mcp_command(&command).0);
        let after=workspace.object_visuals.get(&workspace.selected_object().unwrap()).copied().unwrap_or_default();
        assert_eq!(before.color,after.color);
    }

    #[test]
    fn mcp_camera_command_updates_orbit_view_and_rejects_invalid_fov() {
        let mut workspace=BlenderWorkspace::default();
        let command=json!({"type":"scene_command","action":"set_camera","position":[4.0,3.0,5.0],"target":[1.0,0.0,0.0],"fov":65.0});
        assert!(workspace.execute_mcp_command(&command).0);
        assert_eq!(workspace.camera.target,Vec3::new(1.0,0.0,0.0));
        assert!((workspace.camera.fov-65.0).abs()<0.001);
        assert!(workspace.camera.distance>0.25);
        let invalid=json!({"type":"scene_command","action":"set_camera","fov":180.0});
        assert!(!workspace.execute_mcp_command(&invalid).0);
    }

    #[test]
    fn invalid_camera_command_is_atomic() {
        let mut workspace=BlenderWorkspace::default();
        let before=workspace.camera;
        let command=json!({"type":"scene_command","action":"set_camera","target":[10.0,0.0,0.0],"position":[10.0,0.0,0.0],"fov":90.0});
        assert!(!workspace.execute_mcp_command(&command).0);
        assert_eq!(workspace.camera.target,before.target);
        assert_eq!(workspace.camera.distance,before.distance);
        assert_eq!(workspace.camera.fov,before.fov);
    }

    #[test]
    fn invalid_lighting_command_is_atomic() {
        let mut workspace=BlenderWorkspace::default();
        let before=(workspace.ambient_intensity,workspace.key_intensity,workspace.key_color,workspace.key_position);
        let command=json!({"type":"scene_command","action":"set_lighting","ambient_intensity":2.0,"key_intensity":99.0});
        assert!(!workspace.execute_mcp_command(&command).0);
        assert_eq!(workspace.ambient_intensity,before.0);
        assert_eq!(workspace.key_intensity,before.1);
        assert_eq!(workspace.key_color,before.2);
        assert_eq!(workspace.key_position,before.3);
    }

    #[test]
    fn invalid_transform_command_does_not_partially_mutate_object() {
        let mut workspace=BlenderWorkspace::default();
        let id=workspace.selected_object().unwrap();
        let before=workspace.scene.object(id).unwrap().transform;
        let command=json!({"type":"scene_command","action":"transform_object","object_name":"Cube","position":[4.0,5.0,6.0],"scale":[1.0,0.0,1.0]});
        assert!(!workspace.execute_mcp_command(&command).0);
        assert_eq!(workspace.scene.object(id).unwrap().transform,before);
    }

    #[test]
    fn camera_target_is_the_viewport_projection_center() {
        let mut workspace=BlenderWorkspace::default();
        workspace.camera.target=Vec3::new(3.0,1.0,-2.0);
        let rect=Rect::from_min_size(Pos2::ZERO,Vec2::new(500.0,400.0));
        let (screen,depth)=workspace.project_point(rect,workspace.camera.target).unwrap();
        assert!(screen.distance(rect.center())<0.001);
        assert!(depth>0.0);
    }

    #[test]
    fn hidden_objects_are_not_pickable() {
        let mut workspace=BlenderWorkspace::default();
        let id=workspace.scene.objects().first().unwrap().id;
        let rect=Rect::from_min_size(Pos2::ZERO,Vec2::new(500.0,500.0));
        let center=workspace.project_point(rect,Vec3::ZERO).unwrap().0;
        assert_eq!(workspace.pick_object(rect,center),Some(id));
        workspace.object_visuals.entry(id).or_default().visible=false;
        assert_eq!(workspace.pick_object(rect,center),None);
    }

}
