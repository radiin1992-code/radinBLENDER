use crate::ObjectVisual;
use radinblender_core::{Mesh, Scene, Vec3};
use serde_json::{json, Value};
use std::collections::HashMap;

fn align4(data:&mut Vec<u8>){while data.len()%4!=0{data.push(0);}}
fn append_f32(data:&mut Vec<u8>,values:&[f32])->usize{align4(data);let offset=data.len();for v in values{data.extend_from_slice(&v.to_le_bytes());}offset}
fn append_u32(data:&mut Vec<u8>,values:&[u32])->usize{align4(data);let offset=data.len();for v in values{data.extend_from_slice(&v.to_le_bytes());}offset}
fn srgb_to_linear(v:u8)->f32{let c=v as f32/255.0;if c<=0.04045{c/12.92}else{((c+0.055)/1.055).powf(2.4)}}

pub(super) fn export_scene(scene:&Scene,visuals:&HashMap<u64,ObjectVisual>)->Result<Vec<u8>,String>{
 let mut binary=Vec::new();let mut views=Vec::<Value>::new();let mut accessors=Vec::<Value>::new();let mut materials=Vec::<Value>::new();let mut meshes=Vec::<Value>::new();let mut nodes=Vec::<Value>::new();let mut scene_nodes=Vec::<usize>::new();
 for object in scene.objects(){
  let visual=visuals.get(&object.id).copied().unwrap_or_default();if !visual.visible{continue;}
  let mut positions=Vec::<f32>::new();let mut normals=Vec::<f32>::new();let mut indices=Vec::<u32>::new();let mut min=[f32::INFINITY;3];let mut max=[f32::NEG_INFINITY;3];
  for face in &object.mesh.faces{
   if face.len()<3{continue;}let mut world=Vec::<Vec3>::with_capacity(face.len());
   for &index in face{let vertex=*object.mesh.vertices.get(index).ok_or_else(||format!("Mesh '{}' has invalid face index",object.name))?;let p=object.transform.transform_point(vertex);if !p.is_finite(){return Err(format!("Mesh '{}' has non-finite vertex",object.name));}world.push(p);}
   for tri in 1..world.len()-1{let a=world[0];let b=world[tri];let c=world[tri+1];let normal=(b-a).cross(c-a).normalized().ok_or_else(||format!("Mesh '{}' has degenerate triangle",object.name))?;
    for p in [a,b,c]{let xyz=[p.x,p.y,p.z];for axis in 0..3{min[axis]=min[axis].min(xyz[axis]);max[axis]=max[axis].max(xyz[axis]);}positions.extend_from_slice(&xyz);normals.extend_from_slice(&[normal.x,normal.y,normal.z]);indices.push(indices.len() as u32);}
   }
  }
  if indices.is_empty(){continue;}
  let po=append_f32(&mut binary,&positions);let pv=views.len();views.push(json!({"buffer":0,"byteOffset":po,"byteLength":positions.len()*4,"target":34962}));let pa=accessors.len();accessors.push(json!({"bufferView":pv,"componentType":5126,"count":positions.len()/3,"type":"VEC3","min":min,"max":max}));
  let no=append_f32(&mut binary,&normals);let nv=views.len();views.push(json!({"buffer":0,"byteOffset":no,"byteLength":normals.len()*4,"target":34962}));let na=accessors.len();accessors.push(json!({"bufferView":nv,"componentType":5126,"count":normals.len()/3,"type":"VEC3"}));
  let io=append_u32(&mut binary,&indices);let iv=views.len();views.push(json!({"buffer":0,"byteOffset":io,"byteLength":indices.len()*4,"target":34963}));let ia=accessors.len();accessors.push(json!({"bufferView":iv,"componentType":5125,"count":indices.len(),"type":"SCALAR","min":[0],"max":[indices.len()-1]}));
  let mi=materials.len();materials.push(json!({"name":format!("{} Material",object.name),"pbrMetallicRoughness":{"baseColorFactor":[srgb_to_linear(visual.color.r()),srgb_to_linear(visual.color.g()),srgb_to_linear(visual.color.b()),visual.opacity],"metallicFactor":visual.metalness,"roughnessFactor":visual.roughness},"alphaMode":if visual.opacity<1.0{"BLEND"}else{"OPAQUE"},"doubleSided":true}));
  let mesh=meshes.len();meshes.push(json!({"name":object.name,"primitives":[{"attributes":{"POSITION":pa,"NORMAL":na},"indices":ia,"material":mi,"mode":4}]}));let node=nodes.len();nodes.push(json!({"name":object.name,"mesh":mesh}));scene_nodes.push(node);
 }
 if scene_nodes.is_empty(){return Err("There are no visible polygon meshes to export".to_owned());}
 let binary_len=binary.len();align4(&mut binary);
 let document=json!({"asset":{"version":"2.0","generator":"radinBLENDER native GLB exporter"},"scene":0,"scenes":[{"name":"radinBLENDER Scene","nodes":scene_nodes}],"nodes":nodes,"meshes":meshes,"materials":materials,"accessors":accessors,"bufferViews":views,"buffers":[{"byteLength":binary_len}]});
 let mut json_chunk=serde_json::to_vec(&document).map_err(|e|format!("GLB JSON serialization failed: {e}"))?;while json_chunk.len()%4!=0{json_chunk.push(b' ');}
 let total=12+8+json_chunk.len()+8+binary.len();let mut out=Vec::with_capacity(total);out.extend_from_slice(b"glTF");out.extend_from_slice(&2u32.to_le_bytes());out.extend_from_slice(&(total as u32).to_le_bytes());out.extend_from_slice(&(json_chunk.len() as u32).to_le_bytes());out.extend_from_slice(&0x4E4F534Au32.to_le_bytes());out.extend_from_slice(&json_chunk);out.extend_from_slice(&(binary.len() as u32).to_le_bytes());out.extend_from_slice(&0x004E4942u32.to_le_bytes());out.extend_from_slice(&binary);Ok(out)
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn exports_valid_binary_glb_with_mesh_and_material(){
  let mut scene=Scene::default();scene.add_mesh("Test Cube",Mesh::cube(2.0).unwrap()).unwrap();let mut visuals=HashMap::new();visuals.insert(0,ObjectVisual{color:egui::Color32::from_rgb(12,34,56),roughness:0.3,metalness:0.7,opacity:1.0,visible:true});
  let bytes=export_scene(&scene,&visuals).unwrap();assert_eq!(&bytes[0..4],b"glTF");assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()),2);assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize,bytes.len());
  let len=u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()),0x4E4F534A);let doc:Value=serde_json::from_slice(&bytes[20..20+len]).unwrap();assert_eq!(doc["meshes"].as_array().unwrap().len(),1);assert_eq!(doc["materials"].as_array().unwrap().len(),1);assert_eq!(doc["accessors"].as_array().unwrap().len(),3);
 }
 #[test]fn rejects_scene_with_no_visible_meshes(){let mut scene=Scene::default();scene.add_mesh("Hidden",Mesh::cube(1.0).unwrap()).unwrap();let mut visuals=HashMap::new();visuals.insert(0,ObjectVisual{visible:false,..ObjectVisual::default()});assert!(export_scene(&scene,&visuals).is_err());}
}
