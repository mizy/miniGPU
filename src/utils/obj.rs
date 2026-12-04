use std::collections::HashMap;
use std::io::{BufReader, Cursor};

use tobj::Model;

use crate::{
    components::{material::MaterialTrait, materials, mesh::Mesh},
    entity::Entity,
    mini_gpu::MiniGPU,
    renderer::Renderer,
};

use super::{
    resource::{load_string, load_texture},
    texture::Texture,
};

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub tex_coord: [f32; 2],
    pub normal: [f32; 3],
}

fn load_options() -> tobj::LoadOptions {
    tobj::LoadOptions {
        triangulate: true,
        single_index: true,
        ..Default::default()
    }
}

/// Filesystem/HTTP loading of a `.obj` plus its `.mtl` and diffuse textures.
pub async fn load_obj(path: &std::path::Path, mini_gpu: &mut MiniGPU) -> anyhow::Result<usize> {
    let obj_text = load_string(path.to_str().unwrap()).await?;
    let base_dir = path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf();

    let (models, obj_materials) = {
        let mut reader = BufReader::new(Cursor::new(obj_text));
        let mtl_dir = base_dir.clone();
        // `tobj` 4.x has a synchronous loader. The async variant would drag a
        // `tokio` runtime into the wasm bundle for no benefit.
        let load_mtl = move |p: &std::path::Path| -> tobj::MTLLoadResult {
            let mtl_path = if p.is_absolute() {
                p.to_path_buf()
            } else {
                mtl_dir.join(p)
            };
            let text = std::fs::read_to_string(&mtl_path)
                .map_err(|_| tobj::LoadError::OpenFileFailed)?;
            tobj::load_mtl_buf(&mut BufReader::new(Cursor::new(text)))
        };
        tobj::load_obj_buf(&mut reader, &load_options(), load_mtl)?
    };

    let materials = make_material_map(&base_dir, obj_materials, &HashMap::new(), &mini_gpu.renderer).await?;

    let parent_id = mini_gpu.scene.add_default_entity();
    append_mesh_children(parent_id, mini_gpu, models, materials);
    Ok(parent_id)
}

/// Load a `.obj` from an in-memory bundle produced by the browser, e.g.
/// `{ "models/teapot.obj": bytes, "models/teapot.mtl": bytes, ... }`.
pub async fn load_obj_from_buffers(
    obj_path: &str,
    bundle: &HashMap<String, Vec<u8>>,
    mini_gpu: &mut MiniGPU,
) -> anyhow::Result<usize> {
    let obj_bytes = find_asset(bundle, std::path::Path::new(obj_path), obj_path)
        .ok_or_else(|| anyhow::anyhow!("`{obj_path}` is not present in the asset bundle"))?;

    let (models, obj_materials) = {
        let mut reader = BufReader::new(Cursor::new(obj_bytes));
        let load_mtl = move |p: &std::path::Path| -> tobj::MTLLoadResult {
            let bytes = find_asset(bundle, p, &p.to_string_lossy())
                .ok_or(tobj::LoadError::OpenFileFailed)?;
            tobj::load_mtl_buf(&mut BufReader::new(Cursor::new(bytes)))
        };
        tobj::load_obj_buf(&mut reader, &load_options(), load_mtl)?
    };

    let materials = make_material_map(
        std::path::Path::new(obj_path).parent().unwrap_or(std::path::Path::new("")),
        obj_materials,
        bundle,
        &mini_gpu.renderer,
    )
    .await?;

    let parent_id = mini_gpu.scene.add_default_entity();
    append_mesh_children(parent_id, mini_gpu, models, materials);
    Ok(parent_id)
}

/// Look an asset up under the joined path, the bare name, and the raw string —
/// `.obj` files reference their siblings inconsistently (`mtllib teapot.mtl`
/// vs `mtllib ./models/teapot.mtl`).
fn find_asset<'a>(
    bundle: &'a HashMap<String, Vec<u8>>,
    relative: &std::path::Path,
    raw: &str,
) -> Option<&'a Vec<u8>> {
    let mut candidates: Vec<String> = vec![raw.to_string(), relative.to_string_lossy().to_string()];
    if let Some(name) = relative.file_name() {
        candidates.push(name.to_string_lossy().to_string());
    }
    if let Some(parent) = relative.parent().filter(|p| !p.as_os_str().is_empty()) {
        if let Some(name) = relative.file_name() {
            candidates.push(parent.join(name).to_string_lossy().to_string());
        }
    }
    candidates
        .iter()
        .find_map(|key| bundle.get(key).or_else(|| bundle.get(key.trim_start_matches("./"))))
}

pub async fn make_material_map(
    material_path: &std::path::Path,
    obj_materials: Result<Vec<tobj::Material>, tobj::LoadError>,
    bundle: &HashMap<String, Vec<u8>>,
    renderer: &Renderer,
) -> anyhow::Result<Vec<Box<dyn MaterialTrait>>> {
    let mut materials: Vec<Box<dyn MaterialTrait>> = Vec::new();
    for m in obj_materials.unwrap_or_default() {
        let m_string = match m.diffuse_texture {
            Some(ref name) => name.clone(),
            None => continue,
        };

        let diffuse_path = material_path.join(&m_string);
        let key = diffuse_path.to_string_lossy().to_string();

        let diffuse_texture = match find_asset(bundle, &diffuse_path, &m_string) {
            Some(buffer) => {
                Texture::from_bytes(&renderer.device, &renderer.queue, buffer, &key)?
            }
            None => load_texture(&key, &renderer.device, &renderer.queue).await?,
        };

        materials.push(Box::new(build_blinn_material(m.name, diffuse_texture, renderer)));
        break;
    }
    Ok(materials)
}

/// Bundle-only variant of [`make_material_map`].
///
/// A browser has no filesystem to fall back to, and an `await` inside a
/// `&mut MiniGPU` loader on the wasm side would open the door to JavaScript
/// re-entering the engine mid-load. Requiring every texture to be in the bundle
/// makes the whole load synchronous, which removes that hazard entirely — and
/// the error message says exactly which file was missing.
pub fn make_material_map_from_bundle(
    material_path: &std::path::Path,
    obj_materials: Result<Vec<tobj::Material>, tobj::LoadError>,
    bundle: &HashMap<String, Vec<u8>>,
    renderer: &Renderer,
) -> anyhow::Result<Vec<Box<dyn MaterialTrait>>> {
    let mut materials: Vec<Box<dyn MaterialTrait>> = Vec::new();

    for m in obj_materials.unwrap_or_default() {
        let Some(name) = m.diffuse_texture.clone() else {
            continue;
        };

        let diffuse_path = material_path.join(&name);
        let key = diffuse_path.to_string_lossy().to_string();

        let buffer = find_asset(bundle, &diffuse_path, &name).ok_or_else(|| {
            anyhow::anyhow!(
                "`{name}` is referenced by the .mtl but missing from the bundle \
                 (looked for `{key}`)"
            )
        })?;

        let diffuse_texture =
            Texture::from_bytes(&renderer.device, &renderer.queue, buffer, &key)?;

        materials.push(Box::new(build_blinn_material(m.name, diffuse_texture, renderer)));
        break;
    }

    Ok(materials)
}

/// Load a `.obj` from an in-memory bundle, synchronously.
///
/// The browser entry point: pass every sibling file the model needs (the `.mtl`
/// and any textures it names) keyed by the path the `.obj` refers to.
pub fn load_obj_from_buffers_sync(
    obj_path: &str,
    bundle: &HashMap<String, Vec<u8>>,
    mini_gpu: &mut MiniGPU,
) -> anyhow::Result<usize> {
    let obj_bytes = find_asset(bundle, std::path::Path::new(obj_path), obj_path)
        .ok_or_else(|| anyhow::anyhow!("`{obj_path}` is not present in the asset bundle"))?;

    let (models, obj_materials) = {
        let mut reader = BufReader::new(Cursor::new(obj_bytes));
        let load_mtl = move |p: &std::path::Path| -> tobj::MTLLoadResult {
            let bytes = find_asset(bundle, p, &p.to_string_lossy())
                .ok_or(tobj::LoadError::OpenFileFailed)?;
            tobj::load_mtl_buf(&mut BufReader::new(Cursor::new(bytes)))
        };
        tobj::load_obj_buf(&mut reader, &load_options(), load_mtl)?
    };

    let materials = make_material_map_from_bundle(
        std::path::Path::new(obj_path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("")),
        obj_materials,
        bundle,
        &mini_gpu.renderer,
    )?;

    let parent_id = mini_gpu.scene.add_default_entity();
    append_mesh_children(parent_id, mini_gpu, models, materials);
    Ok(parent_id)
}

fn build_blinn_material(
    name: String,
    diffuse_texture: Texture,
    renderer: &Renderer,
) -> materials::blinn_phong::BlinnPhongMaterial {
    materials::blinn_phong::BlinnPhongMaterial::new(
        materials::blinn_phong::BlinnPhongMaterialConfig {
            name,
            diffuse_texture: Some(diffuse_texture),
            ..Default::default()
        },
        renderer,
    )
}

pub fn append_mesh_children(
    parent: usize,
    mini_gpu: &mut MiniGPU,
    models: Vec<Model>,
    materials: Vec<Box<dyn MaterialTrait>>,
) -> usize {
    let material_ids: Vec<usize> = materials
        .into_iter()
        .map(|m| mini_gpu.scene.add_component(m))
        .collect();

    let fallback_material = material_ids.first().copied();

    for model in models {
        let material_index = model
            .mesh
            .material_id
            .and_then(|id| material_ids.get(id).copied())
            .or(fallback_material);

        let mesh = build_mesh(&mini_gpu.renderer, model.mesh);
        let mut child = Entity::new();
        child.name = model.name;

        let child_id = mini_gpu.scene.add_entity_child(parent, child);
        mini_gpu.scene.set_entity_component(child_id, mesh, "mesh");
        if let Some(material_index) = material_index {
            mini_gpu
                .scene
                .set_entity_component_index(child_id, material_index, "material");
        }
    }
    parent
}

pub fn build_mesh(renderer: &Renderer, mesh: tobj::Mesh) -> Mesh {
    let vertex_count = mesh.positions.len() / 3;
    let mut vertices: Vec<f32> = Vec::with_capacity(vertex_count * 8);
    for i in 0..vertex_count {
        vertices.extend_from_slice(&[
            mesh.positions[i * 3],
            mesh.positions[i * 3 + 1],
            mesh.positions[i * 3 + 2],
            mesh.normals.get(i * 3).copied().unwrap_or(0.0),
            mesh.normals.get(i * 3 + 1).copied().unwrap_or(1.0),
            mesh.normals.get(i * 3 + 2).copied().unwrap_or(0.0),
            mesh.texcoords.get(i * 2).copied().unwrap_or(0.0),
            mesh.texcoords.get(i * 2 + 1).copied().unwrap_or(0.0),
        ]);
    }
    Mesh::new(
        bytemuck::cast_slice(&vertices),
        mesh.indices,
        crate::components::mesh::VertexFormat::PositionNormalTexture,
        renderer,
    )
}

pub fn get_buffer_layout() -> wgpu::VertexBufferLayout<'static> {
    use std::mem;
    wgpu::VertexBufferLayout {
        array_stride: mem::size_of::<ModelVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: mem::size_of::<[f32; 5]>() as wgpu::BufferAddress,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x3,
            },
        ],
    }
}
