//! Project-owned 3D data foundation for radinBLENDER.
//!
//! This crate is deliberately independent of the UI. The editor will call these
//! operations through commands so that viewport tools, undo/redo, automation,
//! and file import/export can share one source of truth.

use std::collections::HashSet;
use std::fmt;
use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn cross(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Option<Self> {
        let length = self.length();
        if !length.is_finite() || length <= f32::EPSILON {
            None
        } else {
            Some(self * (1.0 / length))
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self::Output {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub translation: Vec3,
    /// Euler rotation in radians, applied X then Y then Z.
    pub rotation_euler: Vec3,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation_euler: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn transform_point(self, point: Vec3) -> Vec3 {
        let mut p = Vec3::new(
            point.x * self.scale.x,
            point.y * self.scale.y,
            point.z * self.scale.z,
        );

        let (sx, cx) = self.rotation_euler.x.sin_cos();
        p = Vec3::new(p.x, p.y * cx - p.z * sx, p.y * sx + p.z * cx);

        let (sy, cy) = self.rotation_euler.y.sin_cos();
        p = Vec3::new(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);

        let (sz, cz) = self.rotation_euler.z.sin_cos();
        p = Vec3::new(p.x * cz - p.y * sz, p.x * sz + p.y * cz, p.z);

        p + self.translation
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    /// Each face is an ordered loop of vertex indices.
    pub faces: Vec<Vec<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeshError {
    InvalidSize,
    InvalidResolution,
    EmptyMesh,
    FaceTooSmall { face: usize },
    IndexOutOfBounds { face: usize, vertex: usize },
    NonFiniteVertex { vertex: usize },
    DegenerateFace { face: usize },
    InvalidFaceIndex { face: usize },
    InvalidVertexIndex { vertex: usize },
    InvalidVertexPosition,
    InvalidExtrusionDistance,
    InvalidInsetThickness,
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize => write!(f, "size must be finite and greater than zero"),
            Self::InvalidResolution => write!(f, "primitive resolution is too low or invalid"),
            Self::EmptyMesh => write!(f, "mesh must contain vertices and faces"),
            Self::FaceTooSmall { face } => write!(f, "face {face} has fewer than three vertices"),
            Self::IndexOutOfBounds { face, vertex } => {
                write!(f, "face {face} references missing vertex {vertex}")
            }
            Self::NonFiniteVertex { vertex } => write!(f, "vertex {vertex} is not finite"),
            Self::DegenerateFace { face } => write!(f, "face {face} has no stable normal"),
            Self::InvalidFaceIndex { face } => write!(f, "face index {face} does not exist"),
            Self::InvalidVertexIndex { vertex } => write!(f, "vertex index {vertex} does not exist"),
            Self::InvalidVertexPosition => write!(f, "vertex position must contain finite coordinates"),
            Self::InvalidExtrusionDistance => {
                write!(f, "extrusion distance must be finite and non-zero")
            }
            Self::InvalidInsetThickness => write!(f, "inset thickness must be greater than zero and less than one"),
        }
    }
}

impl std::error::Error for MeshError {}

impl Mesh {
    pub fn cube(size: f32) -> Result<Self, MeshError> {
        if !size.is_finite() || size <= 0.0 {
            return Err(MeshError::InvalidSize);
        }
        let h = size * 0.5;
        let mesh = Self {
            vertices: vec![
                Vec3::new(-h, -h, -h),
                Vec3::new(h, -h, -h),
                Vec3::new(h, h, -h),
                Vec3::new(-h, h, -h),
                Vec3::new(-h, -h, h),
                Vec3::new(h, -h, h),
                Vec3::new(h, h, h),
                Vec3::new(-h, h, h),
            ],
            faces: vec![
                vec![0, 3, 2, 1],
                vec![4, 5, 6, 7],
                vec![0, 1, 5, 4],
                vec![1, 2, 6, 5],
                vec![2, 3, 7, 6],
                vec![3, 0, 4, 7],
            ],
        };
        mesh.validate()?;
        Ok(mesh)
    }


    pub fn plane(size: f32) -> Result<Self, MeshError> {
        if !size.is_finite() || size <= 0.0 { return Err(MeshError::InvalidSize); }
        let h = size * 0.5;
        let mesh = Self {
            vertices: vec![
                Vec3::new(-h, 0.0, -h), Vec3::new(-h, 0.0, h),
                Vec3::new(h, 0.0, h), Vec3::new(h, 0.0, -h),
            ],
            faces: vec![vec![0, 1, 2, 3]],
        };
        mesh.validate()?;
        Ok(mesh)
    }

    pub fn cylinder(radius: f32, depth: f32, segments: usize) -> Result<Self, MeshError> {
        if !radius.is_finite() || !depth.is_finite() || radius <= 0.0 || depth <= 0.0 {
            return Err(MeshError::InvalidSize);
        }
        if !(3..=512).contains(&segments) { return Err(MeshError::InvalidResolution); }
        let half = depth * 0.5;
        let mut vertices = Vec::with_capacity(segments * 2);
        for y in [-half, half] {
            for i in 0..segments {
                let angle = std::f32::consts::TAU * i as f32 / segments as f32;
                vertices.push(Vec3::new(radius * angle.cos(), y, radius * angle.sin()));
            }
        }
        let mut faces = Vec::with_capacity(segments + 2);
        faces.push((0..segments).collect());
        faces.push((segments..segments * 2).rev().collect());
        for i in 0..segments {
            let next = (i + 1) % segments;
            faces.push(vec![i, segments + i, segments + next, next]);
        }
        let mesh = Self { vertices, faces };
        mesh.validate()?;
        Ok(mesh)
    }

    pub fn uv_sphere(radius: f32, segments: usize, rings: usize) -> Result<Self, MeshError> {
        if !radius.is_finite() || radius <= 0.0 { return Err(MeshError::InvalidSize); }
        if segments < 3 || rings < 2 || segments > 256 || rings > 128 {
            return Err(MeshError::InvalidResolution);
        }
        let mut vertices = Vec::with_capacity(2 + (rings - 1) * segments);
        vertices.push(Vec3::new(0.0, -radius, 0.0));
        for ring in 1..rings {
            let latitude = -std::f32::consts::FRAC_PI_2
                + std::f32::consts::PI * ring as f32 / rings as f32;
            let y = radius * latitude.sin();
            let ring_radius = radius * latitude.cos();
            for segment in 0..segments {
                let longitude = std::f32::consts::TAU * segment as f32 / segments as f32;
                vertices.push(Vec3::new(
                    ring_radius * longitude.cos(), y, ring_radius * longitude.sin(),
                ));
            }
        }
        let top = vertices.len();
        vertices.push(Vec3::new(0.0, radius, 0.0));
        let mut faces = Vec::with_capacity(segments * rings);
        let first = 1;
        for segment in 0..segments {
            let next = (segment + 1) % segments;
            faces.push(vec![0, first + segment, first + next]);
        }
        for ring in 0..rings - 2 {
            let lower = 1 + ring * segments;
            let upper = lower + segments;
            for segment in 0..segments {
                let next = (segment + 1) % segments;
                faces.push(vec![lower + segment, upper + segment, upper + next, lower + next]);
            }
        }
        let last = 1 + (rings - 2) * segments;
        for segment in 0..segments {
            let next = (segment + 1) % segments;
            faces.push(vec![top, last + next, last + segment]);
        }
        let mesh = Self { vertices, faces };
        mesh.validate()?;
        Ok(mesh)
    }

    pub fn validate(&self) -> Result<(), MeshError> {
        if self.vertices.is_empty() || self.faces.is_empty() {
            return Err(MeshError::EmptyMesh);
        }
        for (index, vertex) in self.vertices.iter().enumerate() {
            if !vertex.is_finite() {
                return Err(MeshError::NonFiniteVertex { vertex: index });
            }
        }
        for (face_index, face) in self.faces.iter().enumerate() {
            if face.len() < 3 {
                return Err(MeshError::FaceTooSmall { face: face_index });
            }
            for &vertex_index in face {
                if vertex_index >= self.vertices.len() {
                    return Err(MeshError::IndexOutOfBounds {
                        face: face_index,
                        vertex: vertex_index,
                    });
                }
            }
            self.face_normal(face_index)?;
        }
        Ok(())
    }

    pub fn face_normal(&self, face_index: usize) -> Result<Vec3, MeshError> {
        let face = self
            .faces
            .get(face_index)
            .ok_or(MeshError::InvalidFaceIndex { face: face_index })?;
        if face.len() < 3 {
            return Err(MeshError::FaceTooSmall { face: face_index });
        }
        let a = self.vertices[face[0]];
        let b = self.vertices[face[1]];
        let c = self.vertices[face[2]];
        (b - a)
            .cross(c - a)
            .normalized()
            .ok_or(MeshError::DegenerateFace { face: face_index })
    }

    pub fn transformed_vertices(&self, transform: Transform) -> Vec<Vec3> {
        self.vertices
            .iter()
            .copied()
            .map(|point| transform.transform_point(point))
            .collect()
    }

    /// Move one mesh vertex in local object space. Invalid edits are rolled back.
    pub fn set_vertex_position(&mut self, vertex_index: usize, position: Vec3) -> Result<(), MeshError> {
        if !position.is_finite() {
            return Err(MeshError::InvalidVertexPosition);
        }
        if vertex_index >= self.vertices.len() {
            return Err(MeshError::InvalidVertexIndex { vertex: vertex_index });
        }
        let previous = self.vertices[vertex_index];
        self.vertices[vertex_index] = position;
        if let Err(error) = self.validate() {
            self.vertices[vertex_index] = previous;
            return Err(error);
        }
        Ok(())
    }

    /// Translate both endpoints of a canonical mesh edge in local object space.
    /// The operation is atomic: invalid edits restore the original vertex buffer.
    pub fn translate_edge(&mut self, edge: (usize, usize), delta: Vec3) -> Result<(), MeshError> {
        if !delta.is_finite() {
            return Err(MeshError::InvalidVertexPosition);
        }
        let (a, b) = (edge.0.min(edge.1), edge.0.max(edge.1));
        if a == b || a >= self.vertices.len() || b >= self.vertices.len() {
            return Err(MeshError::InvalidVertexIndex { vertex: a.max(b) });
        }
        let is_real_edge = self.faces.iter().any(|face| {
            (0..face.len()).any(|i| {
                let x = face[i];
                let y = face[(i + 1) % face.len()];
                (x.min(y), x.max(y)) == (a, b)
            })
        });
        if !is_real_edge {
            return Err(MeshError::InvalidVertexIndex { vertex: b });
        }
        let previous = self.vertices.clone();
        self.vertices[a] += delta;
        self.vertices[b] += delta;
        if let Err(error) = self.validate() {
            self.vertices = previous;
            return Err(error);
        }
        Ok(())
    }

    /// Extrudes a polygon face along its normal and adds side polygons.
    /// The original face remains as the bottom of the extrusion.
    pub fn extrude_face(
        &mut self,
        face_index: usize,
        distance: f32,
    ) -> Result<(), MeshError> {
        if !distance.is_finite() || distance.abs() <= f32::EPSILON {
            return Err(MeshError::InvalidExtrusionDistance);
        }
        self.validate()?;
        let original = self
            .faces
            .get(face_index)
            .cloned()
            .ok_or(MeshError::InvalidFaceIndex { face: face_index })?;
        let normal = self.face_normal(face_index)?;
        let first_new = self.vertices.len();

        for &index in &original {
            self.vertices.push(self.vertices[index] + normal * distance);
        }

        let top: Vec<usize> = (first_new..first_new + original.len()).collect();
        self.faces.push(top.clone());

        for i in 0..original.len() {
            let next = (i + 1) % original.len();
            self.faces.push(vec![
                original[i],
                original[next],
                top[next],
                top[i],
            ]);
        }

        self.validate()
    }

    /// Remove one polygon face and compact vertices that are no longer referenced.
    pub fn delete_face(&mut self, face_index: usize) -> Result<(), MeshError> {
        self.validate()?;
        if face_index >= self.faces.len() {
            return Err(MeshError::InvalidFaceIndex { face: face_index });
        }
        if self.faces.len() == 1 {
            return Err(MeshError::EmptyMesh);
        }
        self.faces.remove(face_index);
        let mut remap = vec![None; self.vertices.len()];
        let mut compact_vertices = Vec::new();
        for face in &mut self.faces {
            for index in face.iter_mut() {
                let old = *index;
                let new = match remap[old] {
                    Some(mapped) => mapped,
                    None => {
                        let mapped = compact_vertices.len();
                        compact_vertices.push(self.vertices[old]);
                        remap[old] = Some(mapped);
                        mapped
                    }
                };
                *index = new;
            }
        }
        self.vertices = compact_vertices;
        self.validate()
    }

    /// Inset a polygon face toward its centroid, creating a surrounding ring.
    /// Thickness is a normalized fraction in the open interval (0, 1).
    pub fn inset_face(&mut self, face_index: usize, thickness: f32) -> Result<(), MeshError> {
        if !thickness.is_finite() || thickness <= 0.0 || thickness >= 1.0 {
            return Err(MeshError::InvalidInsetThickness);
        }
        self.validate()?;
        let original_faces = self.faces.clone();
        let original = self.faces.get(face_index).cloned()
            .ok_or(MeshError::InvalidFaceIndex { face: face_index })?;
        let mut center = Vec3::ZERO;
        for &index in &original { center += self.vertices[index]; }
        center = center * (1.0 / original.len() as f32);
        let first_new = self.vertices.len();
        for &index in &original {
            let point = self.vertices[index];
            self.vertices.push(point + (center - point) * thickness);
        }
        let inner: Vec<usize> = (first_new..first_new + original.len()).collect();
        self.faces[face_index] = inner.clone();
        for i in 0..original.len() {
            let next = (i + 1) % original.len();
            self.faces.push(vec![original[i], original[next], inner[next], inner[i]]);
        }
        if let Err(error) = self.validate() {
            self.vertices.truncate(first_new);
            self.faces = original_faces;
            return Err(error);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object3D {
    pub id: u64,
    pub name: String,
    pub mesh: Mesh,
    pub transform: Transform,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    objects: Vec<Object3D>,
    next_id: u64,
}

impl Scene {
    pub fn objects(&self) -> &[Object3D] {
        &self.objects
    }

    pub fn object(&self, id: u64) -> Option<&Object3D> {
        self.objects.iter().find(|object| object.id == id)
    }

    pub fn object_mut(&mut self, id: u64) -> Option<&mut Object3D> {
        self.objects.iter_mut().find(|object| object.id == id)
    }

    pub fn add_mesh(&mut self, name: impl Into<String>, mesh: Mesh) -> Result<u64, MeshError> {
        mesh.validate()?;
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.objects.push(Object3D {
            id,
            name: name.into(),
            mesh,
            transform: Transform::default(),
        });
        Ok(id)
    }

    pub fn add_cube(&mut self, name: impl Into<String>, size: f32) -> Result<u64, MeshError> {
        self.add_mesh(name, Mesh::cube(size)?)
    }

    pub fn remove_object(&mut self, id: u64) -> bool {
        let before = self.objects.len();
        self.objects.retain(|object| object.id != id);
        self.objects.len() != before
    }
}


/// Stable, versioned project container. The editable polygon mesh remains the
/// source of truth; renderer-specific triangulation is intentionally excluded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub format_version: u32,
    pub scene: Scene,
}

impl ProjectFile {
    pub const CURRENT_VERSION: u32 = 1;

    pub fn new(scene: Scene) -> Self {
        Self { format_version: Self::CURRENT_VERSION, scene }
    }

    pub fn to_json(&self) -> Result<String, ProjectError> {
        serde_json::to_string_pretty(self).map_err(ProjectError::Json)
    }

    pub fn from_json(source: &str) -> Result<Self, ProjectError> {
        let project: Self = serde_json::from_str(source).map_err(ProjectError::Json)?;
        if project.format_version != Self::CURRENT_VERSION {
            return Err(ProjectError::UnsupportedVersion(project.format_version));
        }
        let mut ids = HashSet::with_capacity(project.scene.objects.len());
        let mut max_id = None;
        for object in project.scene.objects() {
            if !ids.insert(object.id) {
                return Err(ProjectError::DuplicateObjectId(object.id));
            }
            max_id = Some(max_id.map_or(object.id, |current: u64| current.max(object.id)));
            object.mesh.validate().map_err(ProjectError::InvalidMesh)?;
            if !object.transform.translation.is_finite()
                || !object.transform.rotation_euler.is_finite()
                || !object.transform.scale.is_finite()
            {
                return Err(ProjectError::InvalidTransform { object: object.id });
            }
        }
        if max_id.is_some_and(|id| project.scene.next_id <= id) {
            return Err(ProjectError::InvalidNextObjectId);
        }
        Ok(project)
    }
}

#[derive(Debug)]
pub enum ProjectError {
    Json(serde_json::Error),
    UnsupportedVersion(u32),
    InvalidMesh(MeshError),
    InvalidTransform { object: u64 },
    DuplicateObjectId(u64),
    InvalidNextObjectId,
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "project JSON error: {error}"),
            Self::UnsupportedVersion(version) => write!(f, "unsupported project version {version}"),
            Self::InvalidMesh(error) => write!(f, "invalid project mesh: {error}"),
            Self::InvalidTransform { object } => write!(f, "object {object} has a non-finite transform"),
            Self::DuplicateObjectId(id) => write!(f, "project contains duplicate object id {id}"),
            Self::InvalidNextObjectId => write!(f, "next object id must be greater than every existing object id"),
        }
    }
}

impl std::error::Error for ProjectError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_has_valid_closed_box_topology() {
        let cube = Mesh::cube(2.0).unwrap();
        assert_eq!(cube.vertices.len(), 8);
        assert_eq!(cube.faces.len(), 6);
        cube.validate().unwrap();
    }


    #[test]
    fn plane_cylinder_and_uv_sphere_generate_valid_meshes() {
        let plane = Mesh::plane(4.0).unwrap();
        let cylinder = Mesh::cylinder(1.0, 2.0, 16).unwrap();
        let sphere = Mesh::uv_sphere(1.0, 16, 8).unwrap();
        plane.validate().unwrap();
        cylinder.validate().unwrap();
        sphere.validate().unwrap();
        assert_eq!(plane.faces.len(), 1);
        assert_eq!(cylinder.faces.len(), 18);
        assert_eq!(sphere.vertices.len(), 114);
        assert_eq!(sphere.faces.len(), 128);
    }

    #[test]
    fn primitives_reject_invalid_resolution() {
        assert_eq!(Mesh::cylinder(1.0, 2.0, 2), Err(MeshError::InvalidResolution));
        assert_eq!(Mesh::uv_sphere(1.0, 16, 1), Err(MeshError::InvalidResolution));
    }

    #[test]
    fn cube_rejects_invalid_size() {
        assert_eq!(Mesh::cube(0.0), Err(MeshError::InvalidSize));
        assert_eq!(Mesh::cube(f32::NAN), Err(MeshError::InvalidSize));
    }

    #[test]
    fn transform_scales_then_translates() {
        let transform = Transform {
            translation: Vec3::new(3.0, 0.0, 0.0),
            rotation_euler: Vec3::ZERO,
            scale: Vec3::new(2.0, 1.0, 1.0),
        };
        assert_eq!(
            transform.transform_point(Vec3::new(1.0, 2.0, 3.0)),
            Vec3::new(5.0, 2.0, 3.0)
        );
    }

    #[test]
    fn vertex_edit_changes_real_mesh_geometry() {
        let mut mesh = Mesh::cube(2.0).unwrap();
        mesh.set_vertex_position(0, Vec3::new(-2.0, -1.0, -1.0)).unwrap();
        assert_eq!(mesh.vertices[0], Vec3::new(-2.0, -1.0, -1.0));
        mesh.validate().unwrap();
    }

    #[test]
    fn invalid_vertex_edit_is_rejected_without_corrupting_mesh() {
        let mut mesh = Mesh::cube(2.0).unwrap();
        let before = mesh.clone();
        assert!(mesh.set_vertex_position(99, Vec3::ZERO).is_err());
        assert!(mesh.set_vertex_position(0, Vec3::new(f32::NAN, 0.0, 0.0)).is_err());
        assert_eq!(mesh, before);
    }

    #[test]
    fn edge_translation_moves_both_endpoints_atomically() {
        let mut mesh = Mesh::cube(2.0).unwrap();
        let before = mesh.clone();
        mesh.translate_edge((0, 1), Vec3::new(0.0, 1.0, 0.0)).unwrap();
        assert_eq!(mesh.vertices[0], before.vertices[0] + Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(mesh.vertices[1], before.vertices[1] + Vec3::new(0.0, 1.0, 0.0));
        mesh.validate().unwrap();
        let after = mesh.clone();
        assert!(mesh.translate_edge((0, 1), Vec3::new(f32::NAN, 0.0, 0.0)).is_err());
        assert_eq!(mesh, after);
        assert!(mesh.translate_edge((0, 7), Vec3::ZERO).is_err());
    }

    #[test]
    fn face_extrusion_adds_cap_and_sides() {
        let mut cube = Mesh::cube(2.0).unwrap();
        cube.extrude_face(1, 1.5).unwrap();
        assert_eq!(cube.vertices.len(), 12);
        assert_eq!(cube.faces.len(), 11);
        cube.validate().unwrap();
    }

    #[test]
    fn deleting_face_compacts_unreferenced_vertices() {
        let mut cube = Mesh::cube(2.0).unwrap();
        cube.delete_face(1).unwrap();
        assert_eq!(cube.faces.len(), 5);
        assert_eq!(cube.vertices.len(), 8);
        cube.validate().unwrap();
    }

    #[test]
    fn deleting_only_face_is_rejected_without_invalid_mesh() {
        let mut mesh = Mesh { vertices: vec![Vec3::ZERO, Vec3::ONE, Vec3::new(1.0, 0.0, 0.0)], faces: vec![vec![0, 1, 2]] };
        assert_eq!(mesh.delete_face(0), Err(MeshError::EmptyMesh));
        assert_eq!(mesh.faces.len(), 1);
    }

    #[test]
    fn face_inset_creates_inner_face_and_ring() {
        let mut cube = Mesh::cube(2.0).unwrap();
        cube.inset_face(1, 0.2).unwrap();
        assert_eq!(cube.vertices.len(), 12);
        assert_eq!(cube.faces.len(), 10);
        assert_eq!(cube.faces[1].len(), 4);
        cube.validate().unwrap();
    }

    #[test]
    fn invalid_face_inset_is_rejected_without_mutation() {
        let mut cube = Mesh::cube(2.0).unwrap();
        let before = cube.clone();
        assert_eq!(cube.inset_face(1, 0.0), Err(MeshError::InvalidInsetThickness));
        assert_eq!(cube.inset_face(1, 1.0), Err(MeshError::InvalidInsetThickness));
        assert_eq!(cube, before);
    }

    #[test]
    fn scene_adds_and_removes_objects() {
        let mut scene = Scene::default();
        let id = scene.add_cube("Cube", 1.0).unwrap();
        assert_eq!(scene.object(id).unwrap().name, "Cube");
        assert!(scene.remove_object(id));
        assert!(scene.object(id).is_none());
    }
    #[test]
    fn project_json_round_trip_preserves_polygon_topology_and_ids() {
        let mut scene = Scene::default();
        let id = scene.add_cube("Editable Cube", 2.0).unwrap();
        let object = scene.object_mut(id).unwrap();
        object.mesh.extrude_face(1, 0.75).unwrap();
        object.transform.translation = Vec3::new(1.0, 2.0, 3.0);

        let encoded = ProjectFile::new(scene.clone()).to_json().unwrap();
        let decoded = ProjectFile::from_json(&encoded).unwrap();
        assert_eq!(decoded.scene, scene);
        assert_eq!(decoded.scene.object(id).unwrap().mesh.faces.len(), 11);
    }

    #[test]
    fn project_loader_rejects_unknown_format_versions() {
        let json = r#"{"format_version":99,"scene":{"objects":[],"next_id":0}}"#;
        assert!(matches!(ProjectFile::from_json(json), Err(ProjectError::UnsupportedVersion(99))));
    }

    #[test]
    fn project_loader_rejects_duplicate_object_ids() {
        let json = r#"{
            "format_version":1,
            "scene":{"objects":[
                {"id":4,"name":"A","mesh":{"vertices":[{"x":0.0,"y":0.0,"z":0.0},{"x":1.0,"y":0.0,"z":0.0},{"x":0.0,"y":1.0,"z":0.0}],"faces":[[0,1,2]]},"transform":{"translation":{"x":0.0,"y":0.0,"z":0.0},"rotation_euler":{"x":0.0,"y":0.0,"z":0.0},"scale":{"x":1.0,"y":1.0,"z":1.0}}},
                {"id":4,"name":"B","mesh":{"vertices":[{"x":0.0,"y":0.0,"z":0.0},{"x":1.0,"y":0.0,"z":0.0},{"x":0.0,"y":1.0,"z":0.0}],"faces":[[0,1,2]]},"transform":{"translation":{"x":0.0,"y":0.0,"z":0.0},"rotation_euler":{"x":0.0,"y":0.0,"z":0.0},"scale":{"x":1.0,"y":1.0,"z":1.0}}}
            ],"next_id":5}
        }"#;
        assert!(matches!(ProjectFile::from_json(json), Err(ProjectError::DuplicateObjectId(4))));
    }

    #[test]
    fn project_loader_rejects_reused_next_object_id() {
        let mut scene = Scene::default();
        scene.add_cube("Cube", 1.0).unwrap();
        let mut value = serde_json::to_value(ProjectFile::new(scene)).unwrap();
        value["scene"]["next_id"] = serde_json::json!(0);
        let json = serde_json::to_string(&value).unwrap();
        assert!(matches!(ProjectFile::from_json(&json), Err(ProjectError::InvalidNextObjectId)));
    }

    #[test]
    fn project_loader_rejects_invalid_mesh_topology() {
        let json = r#"{
            "format_version":1,
            "scene":{"objects":[{"id":0,"name":"Broken","mesh":{"vertices":[{"x":0.0,"y":0.0,"z":0.0}],"faces":[[0,4,0]]},"transform":{"translation":{"x":0.0,"y":0.0,"z":0.0},"rotation_euler":{"x":0.0,"y":0.0,"z":0.0},"scale":{"x":1.0,"y":1.0,"z":1.0}}}],"next_id":1}
        }"#;
        assert!(matches!(ProjectFile::from_json(json), Err(ProjectError::InvalidMesh(_))));
    }

}
