//! Helpers that turn flat, JS-friendly arguments into scene components.
//!
//! Keeping this separate from [`crate::Engine`] means the `#[wasm_bindgen]`
//! surface stays thin and the interesting logic is plain Rust.
//!
//! Everything here takes **flat arrays** — the shape that crosses the
//! JavaScript/wasm boundary cheaply — and interleaves them into the vertex
//! layouts the engine's shaders expect. The attribute locations are fixed:
//!
//! | attribute | location | format  |
//! | --------- | -------- | ------- |
//! | position  | 0        | `vec3`  |
//! | normal    | 1        | `vec3`  |
//! | uv        | 2        | `vec2`  |
//!
//! Interleaving is not optional: `Mesh` takes one vertex buffer with one stride,
//! so a mesh that wants normals *and* UVs has to say so up front rather than
//! bind three separate buffers.

use glam::{Mat4, Vec3};
use mini_gpu::{
    components::{
        instance::{Instance, InstanceData},
        lights::directional_light::{DirectionalLight, DirectionalLightUniform},
        material::{Material, MaterialConfig, MaterialTrait},
        materials::{
            basic::{BasicMaterial, BasicMaterialConfig},
            blinn_phong::{BlinnPhongMaterial, BlinnPhongMaterialConfig},
            shader::ShaderParser,
            shaderlib::INSTANCE_TEXTURED_SHADER,
            sprite::{SpriteMaterial, SpriteMaterialConfig},
        },
        mesh::{Mesh, VertexFormat},
        perspective_camera::{CameraTrait, PerspectiveCamera},
    },
    entity::{mesh_line, sprite_entity, Entity},
    renderer::Renderer,
    scene::Scene,
    utils::texture::Texture,
};

/// Create a camera-facing, size-stable quad (a "sprite"/billboard).
///
/// The quad is generated in the vertex shader from a single centre point, so
/// the mesh only carries `n` copies of the position and moving it later is a
/// tiny buffer write.
pub fn create_sprite(
    scene: &mut Scene,
    renderer: &Renderer,
    position: Vec3,
    width: f32,
    height: f32,
    texture: Texture,
) -> Result<usize, String> {
    if !(width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
        return Err(format!("sprite size must be positive, got {width}x{height}"));
    }

    let entity_id = scene.add_entity(Entity::new());
    sprite_entity::make_mesh(position, renderer, scene, entity_id);
    sprite_entity::make_material(
        renderer,
        scene,
        SpriteMaterialConfig {
            width,
            height,
            texture: Some(texture),
            ..Default::default()
        },
        entity_id,
    );
    Ok(entity_id)
}

/// A solid-coloured, unlit mesh built from raw `xyz` positions.
pub fn create_colored_mesh(
    scene: &mut Scene,
    renderer: &Renderer,
    positions: &[f32],
    indices: &[u32],
    color: [f32; 4],
) -> Result<usize, String> {
    validate_geometry(positions, indices)?;

    let mesh = Mesh::new_position_only(positions.to_vec(), indices.to_vec(), renderer);
    let material = BasicMaterial::new(
        BasicMaterialConfig {
            color,
            ..Default::default()
        },
        renderer,
    );

    let entity_id = scene.add_entity(Entity::new());
    scene.set_entity_component(entity_id, mesh, "mesh");
    scene.set_entity_component::<Box<dyn MaterialTrait>>(
        entity_id,
        Box::new(material),
        "material",
    );
    Ok(entity_id)
}

/// A Blinn-Phong shaded mesh; needs a light in the scene (the default one is
/// enough) and per-vertex normals.
pub fn create_lit_mesh(
    scene: &mut Scene,
    renderer: &Renderer,
    positions: &[f32],
    indices: &[u32],
    normals: &[f32],
    color: [f32; 4],
) -> Result<usize, String> {
    validate_geometry(positions, indices)?;
    if normals.len() != positions.len() {
        return Err(format!(
            "normals must have the same length as positions ({} != {})",
            normals.len(),
            positions.len()
        ));
    }

    // Interleave position + normal into one vertex buffer (stride 24).
    let vertex_count = positions.len() / 3;
    let mut interleaved = Vec::with_capacity(vertex_count * 6);
    for i in 0..vertex_count {
        interleaved.extend_from_slice(&positions[i * 3..i * 3 + 3]);
        interleaved.extend_from_slice(&normals[i * 3..i * 3 + 3]);
    }

    let mesh = Mesh::new(
        bytemuck::cast_slice(&interleaved),
        indices.to_vec(),
        VertexFormat::PositionNormal,
        renderer,
    );
    let material = BlinnPhongMaterial::new(
        BlinnPhongMaterialConfig {
            diffuse_color: Vec3::new(color[0], color[1], color[2]),
            opacity: color[3],
            ..Default::default()
        },
        renderer,
    );

    let entity_id = scene.add_entity(Entity::new());
    scene.set_entity_component(entity_id, mesh, "mesh");
    scene.set_entity_component::<Box<dyn MaterialTrait>>(
        entity_id,
        Box::new(material),
        "material",
    );
    Ok(entity_id)
}

fn validate_geometry(positions: &[f32], indices: &[u32]) -> Result<(), String> {
    if positions.is_empty() {
        return Err("positions must not be empty".to_string());
    }
    if positions.len() % 3 != 0 {
        return Err(format!(
            "positions must be a multiple of 3 (xyz per vertex), got {}",
            positions.len()
        ));
    }
    if indices.is_empty() {
        return Err("indices must not be empty".to_string());
    }
    let vertex_count = (positions.len() / 3) as u32;
    if let Some(bad) = indices.iter().find(|i| **i >= vertex_count) {
        return Err(format!(
            "index {bad} is out of range for {vertex_count} vertices"
        ));
    }
    Ok(())
}

/// Interleave `position` (vec3) and `uv` (vec2) into one 20-byte-stride buffer.
fn interleave_position_uv(positions: &[f32], uvs: &[f32]) -> Result<Vec<f32>, String> {
    let vertex_count = positions.len() / 3;
    let expected = vertex_count * 2;
    if uvs.len() != expected {
        return Err(format!(
            "uvs must have two components per vertex ({} != {})",
            uvs.len(),
            expected
        ));
    }

    let mut interleaved = Vec::with_capacity(vertex_count * 5);
    for i in 0..vertex_count {
        interleaved.extend_from_slice(&positions[i * 3..i * 3 + 3]);
        interleaved.extend_from_slice(&uvs[i * 2..i * 2 + 2]);
    }
    Ok(interleaved)
}

/// A textured mesh: `position + uv`, drawn with the built-in basic material.
pub fn create_textured_mesh(
    scene: &mut Scene,
    renderer: &Renderer,
    positions: &[f32],
    indices: &[u32],
    uvs: &[f32],
    texture: Texture,
) -> Result<usize, String> {
    validate_geometry(positions, indices)?;
    let interleaved = interleave_position_uv(positions, uvs)?;

    let mesh = Mesh::new(
        bytemuck::cast_slice(&interleaved),
        indices.to_vec(),
        VertexFormat::PositionTexture,
        renderer,
    );
    let material = BasicMaterial::new(
        BasicMaterialConfig {
            texture: Some(texture),
            ..Default::default()
        },
        renderer,
    );

    let entity_id = entity_with_mesh(scene, mesh);
    Ok(attach(scene, entity_id, material))
}

/// A mesh rendered by a caller-supplied WGSL material.
///
/// The source goes through the engine's preprocessor, so `#include <CameraUniform>`
/// and friends work exactly as they do for a built-in shader. `uniforms` lands in
/// the material's group-0 uniform buffer; a shader that declares
/// `@group(0) @binding(0) var<uniform> anything: T` can read it directly.
pub fn create_shader_mesh(
    scene: &mut Scene,
    renderer: &Renderer,
    positions: &[f32],
    indices: &[u32],
    wgsl: &str,
    uniforms: &[f32],
) -> Result<usize, String> {
    validate_geometry(positions, indices)?;
    if wgsl.trim().is_empty() {
        return Err("the shader source is empty".to_string());
    }

    let mut parser = ShaderParser::new();
    let shader = parser.parse_shader(wgsl);

    let mesh = Mesh::new_position_only(positions.to_vec(), indices.to_vec(), renderer);
    let material = Material::new(
        MaterialConfig {
            shader,
            topology: wgpu::PrimitiveTopology::TriangleList,
            uniforms: uniforms.to_vec(),
        },
        renderer,
    );

    let entity_id = entity_with_mesh(scene, mesh);
    Ok(attach(scene, entity_id, material))
}

/// One textured draw call covering every transform in `transforms`.
///
/// `transforms` is a flat array of **column-major** 4x4 matrices, 16 floats per
/// instance — the same order `mat4.to_cols_array()` produces in WGSL terms, and
/// the order [`mini_gpu::components::instance::InstanceData`] stores.
pub fn create_instanced_mesh(
    scene: &mut Scene,
    renderer: &Renderer,
    positions: &[f32],
    indices: &[u32],
    uvs: &[f32],
    texture: Texture,
    transforms: &[f32],
) -> Result<usize, String> {
    validate_geometry(positions, indices)?;
    let interleaved = interleave_position_uv(positions, uvs)?;

    if transforms.is_empty() {
        return Err("transforms must not be empty".to_string());
    }
    if transforms.len() % 16 != 0 {
        return Err(format!(
            "transforms must be a multiple of 16 (one column-major mat4 each), got {}",
            transforms.len()
        ));
    }

    let instance_data = transforms
        .chunks_exact(16)
        .map(|chunk| {
            let mut data = [[0.0f32; 4]; 4];
            for column in 0..4 {
                for row in 0..4 {
                    data[column][row] = chunk[column * 4 + row];
                }
            }
            InstanceData { data }
        })
        .collect::<Vec<_>>();

    let mesh = Mesh::new(
        bytemuck::cast_slice(&interleaved),
        indices.to_vec(),
        VertexFormat::PositionTexture,
        renderer,
    );

    // The built-in instance shader is the whole point of this call: it already
    // knows the instance matrix arrives at locations 5..8.
    let mut parser = ShaderParser::new();
    let material = BasicMaterial::new(
        BasicMaterialConfig {
            shader: Some(parser.parse_shader(INSTANCE_TEXTURED_SHADER)),
            texture: Some(texture),
            ..Default::default()
        },
        renderer,
    );

    let entity_id = entity_with_mesh(scene, mesh);
    let entity_id = attach(scene, entity_id, material);
    scene.set_entity_component(entity_id, Instance::new(instance_data, renderer), "instance");
    Ok(entity_id)
}

/// A screen-width polyline through `points` (flat `xyz`).
///
/// `width` is in **world units**, which under an orthographic camera is also
/// screen units — the usual reason a graph story wants an orthographic camera.
pub fn create_line(
    scene: &mut Scene,
    renderer: &Renderer,
    points: &[f32],
    width: f32,
    color: [f32; 4],
) -> Result<usize, String> {
    if points.len() < 6 {
        return Err("a line needs at least two points (6 floats)".to_string());
    }
    if points.len() % 3 != 0 {
        return Err(format!(
            "points must be a multiple of 3 (xyz each), got {}",
            points.len()
        ));
    }
    if !(width.is_finite() && width > 0.0) {
        return Err(format!("line width must be positive, got {width}"));
    }

    let path = points
        .chunks_exact(3)
        .map(|p| Vec3::new(p[0], p[1], p[2]))
        .collect::<Vec<_>>();

    let entity_id = scene.add_entity(Entity::new());
    mesh_line::make_mesh(&path, width, renderer, scene, entity_id);
    mesh_line::make_material(renderer, scene, color.to_vec(), entity_id);
    Ok(entity_id)
}

/// Add another directional light and return its entity id.
///
/// `bind_index` is picked automatically: the environment bind group merges the
/// camera and every light into group 1, and a duplicate index silently
/// overwrites an existing light rather than adding one.
pub fn create_directional_light(
    scene: &mut Scene,
    renderer: &Renderer,
    uniform: DirectionalLightUniform,
) -> usize {
    let bind_index = next_light_bind_index(scene);
    let light = DirectionalLight::new(renderer, bind_index, uniform);
    let entity_id = scene.add_entity(Entity::new());
    scene.set_entity_component::<Box<dyn mini_gpu::components::lights::light::LightTrait>>(
        entity_id,
        Box::new(light),
        "light",
    );
    entity_id
}

/// The first bind index not already taken by a light in the scene.
fn next_light_bind_index(scene: &Scene) -> u32 {
    let mut used = Vec::new();
    for entity in &scene.entities {
        if !entity.has_component("light") {
            continue;
        }
        let light = scene.get_entity_component::<
            Box<dyn mini_gpu::components::lights::light::LightTrait>,
        >(entity, "light");
        used.push(light.get_bind_index());
    }

    // The camera sits at binding 0 of the environment group, so lights start at 1.
    (1u32..).find(|index| !used.contains(index)).unwrap_or(1)
}

/// Overwrite a light's uniform and push it to the GPU.
pub fn update_directional_light<F>(
    scene: &Scene,
    renderer: &Renderer,
    entity_id: usize,
    f: F,
) -> Result<(), String>
where
    F: FnOnce(&mut DirectionalLightUniform, u32),
{
    let entity = scene
        .entities
        .get(entity_id)
        .ok_or_else(|| format!("entity {entity_id} does not exist"))?;
    if !entity.has_component("light") {
        return Err(format!("entity {entity_id} has no light"));
    }

    let light = scene
        .get_entity_component_mut::<Box<dyn mini_gpu::components::lights::light::LightTrait>>(
            entity, "light",
        );
    let light = light
        .as_any_mut()
        .downcast_mut::<DirectionalLight>()
        .ok_or_else(|| format!("entity {entity_id} is not a directional light"))?;

    let bind_index = light.bind_index;
    f(&mut light.uniform, bind_index);
    light.update_buffer(renderer);
    Ok(())
}

/// Swap the default camera for an orthographic one.
///
/// `width` is the visible world width; under an orthographic projection world
/// units map straight to screen, which is what 2D / chart / CAD views want.
/// The camera entity is *replaced in place* rather than a second one being
/// added — a scene with two default cameras renders through whichever one
/// `default_camera` happens to point at, which is not a fun bug to find.
pub fn use_orthographic_camera(
    scene: &mut Scene,
    renderer: &Renderer,
    width: f32,
    aspect: f32,
) -> Result<(), String> {
    if !(width.is_finite() && width > 0.0) {
        return Err(format!("orthographic width must be positive, got {width}"));
    }
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };

    let camera = mini_gpu::components::orthographic_camera::OrthographicCamera::new(
        mini_gpu::components::orthographic_camera::OrthographicCameraConfig {
            width,
            aspect,
            ..Default::default()
        },
        renderer,
    );

    replace_default_camera(scene, Box::new(camera))
}

/// Swap the default camera back for a perspective one with the given FOV.
///
/// `PerspectiveCameraConfig` has an inherent `default()` rather than the `Default`
/// trait, so it has to be named explicitly — `..Default::default()` will not do.
pub fn use_perspective_camera(
    scene: &mut Scene,
    renderer: &Renderer,
    fov: f32,
    aspect: f32,
) -> Result<(), String> {
    let mut config = mini_gpu::components::perspective_camera::PerspectiveCameraConfig::default();
    config.fov = fov;
    if aspect.is_finite() && aspect > 0.0 {
        config.aspect = aspect;
    }

    let camera = PerspectiveCamera::new(config, renderer);
    replace_default_camera(scene, Box::new(camera))
}

fn replace_default_camera(scene: &mut Scene, camera: Box<dyn CameraTrait>) -> Result<(), String> {
    let entity_id = scene
        .default_camera
        .ok_or_else(|| "the scene has no default camera to replace".to_string())?;

    scene.set_entity_component::<Box<dyn CameraTrait>>(entity_id, camera, "camera");
    Ok(())
}

/// Whether the scene's default camera is orthographic.
pub fn camera_projection_name(scene: &Scene, renderer: &Renderer) -> String {
    let Some(entity_id) = scene.default_camera else {
        return "none".to_string();
    };
    let Some(entity) = scene.entities.get(entity_id) else {
        return "none".to_string();
    };
    if !entity.has_component("camera") {
        return "none".to_string();
    }

    let camera = scene.get_entity_component_mut::<Box<dyn CameraTrait>>(entity, "camera");
    let _ = renderer;
    camera.get_type()
}

/// Move the default camera, whether it is perspective or orthographic.
///
/// The two camera types have separate config structs and `CameraTrait` exposes
/// neither position nor target, so this downcasts to whichever one is actually
/// installed. Doing it here means `setCameraPosition` keeps working after
/// [`use_orthographic_camera`] — otherwise it would silently do nothing, which
/// is a genuinely confusing way to lose an afternoon.
pub fn set_default_camera_position(
    scene: &Scene,
    renderer: &Renderer,
    position: Vec3,
) -> Result<(), String> {
    let applied = with_default_camera_any_mut(scene, renderer, |camera| {
        if let Some(perspective) =
            camera.as_any().downcast_mut::<PerspectiveCamera>()
        {
            perspective.config.position = position;
            return true;
        }
        if let Some(orthographic) = camera
            .as_any()
            .downcast_mut::<mini_gpu::components::orthographic_camera::OrthographicCamera>()
        {
            orthographic.config.position = position;
            return true;
        }
        false
    });

    match applied {
        None => Err("the scene has no default camera".to_string()),
        Some(false) => Err("the default camera is of an unknown type".to_string()),
        Some(true) => Ok(()),
    }
}

/// Aim the default camera at `target`, whichever projection it uses.
pub fn set_default_camera_target(
    scene: &Scene,
    renderer: &Renderer,
    target: Vec3,
) -> Result<(), String> {
    let applied = with_default_camera_any_mut(scene, renderer, |camera| {
        if let Some(perspective) =
            camera.as_any().downcast_mut::<PerspectiveCamera>()
        {
            perspective.config.target = target;
            return true;
        }
        if let Some(orthographic) = camera
            .as_any()
            .downcast_mut::<mini_gpu::components::orthographic_camera::OrthographicCamera>()
        {
            orthographic.config.target = target;
            return true;
        }
        false
    });

    match applied {
        None => Err("the scene has no default camera".to_string()),
        Some(false) => Err("the default camera is of an unknown type".to_string()),
        Some(true) => Ok(()),
    }
}

/// Read the default camera's position, whichever projection it uses.
pub fn default_camera_position(scene: &Scene, renderer: &Renderer) -> Option<Vec3> {
    with_default_camera_any_mut(scene, renderer, |camera| {
        if let Some(perspective) = camera.as_any().downcast_mut::<PerspectiveCamera>() {
            return Some(perspective.config.position);
        }
        camera
            .as_any()
            .downcast_mut::<mini_gpu::components::orthographic_camera::OrthographicCamera>()
            .map(|orthographic| orthographic.config.position)
    })
    .flatten()
}

/// Run `f` on the default camera as a `dyn CameraTrait` and refresh its uniform.
///
/// `CameraTrait` deliberately exposes no position/target/FOV — each camera type
/// has its own config — so callers downcast inside `f` and report whether they
/// recognised the camera. Returns `None` when the scene has no default camera,
/// `Some(false)` when `f` did not recognise it.
pub fn with_default_camera_any_mut<R>(
    scene: &Scene,
    renderer: &Renderer,
    f: impl FnOnce(&mut dyn CameraTrait) -> R,
) -> Option<R> {
    let entity = default_camera_entity(scene)?;
    let camera = scene.get_entity_component_mut::<Box<dyn CameraTrait>>(entity, "camera");
    let result = f(camera.as_mut());
    camera.update_bind_group(renderer);
    Some(result)
}

fn default_camera_entity(scene: &Scene) -> Option<&Entity> {
    let entity_id = scene.default_camera?;
    scene.entities.get(entity_id)
}

/// Register a mesh with the scene and return its entity id.
fn entity_with_mesh(scene: &mut Scene, mesh: Mesh) -> usize {
    let entity_id = scene.add_entity(Entity::new());
    scene.set_entity_component(entity_id, mesh, "mesh");
    entity_id
}

/// Attach a material to an entity that already owns a mesh.
fn attach(scene: &mut Scene, entity_id: usize, material: impl MaterialTrait + 'static) -> usize {
    scene.set_entity_component::<Box<dyn MaterialTrait>>(
        entity_id,
        Box::new(material),
        "material",
    );
    entity_id
}

/// Build a column-major `mat4` from a translation, uniform scale and an X rotation.
///
/// Used by the instance path, where the alternative is asking JavaScript to
/// write out 16 floats by hand for every quad.
pub fn compose_transform(translation: [f32; 3], scale: [f32; 3], rotation_x: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::from(scale),
        glam::Quat::from_rotation_x(rotation_x),
        Vec3::from(translation),
    )
}

/// Move a sprite (or any position-only mesh) by rewriting its vertex data.
pub fn set_mesh_position(
    scene: &Scene,
    queue: &wgpu::Queue,
    entity_id: usize,
    position: Vec3,
) -> Result<(), String> {
    let entity = scene
        .entities
        .get(entity_id)
        .ok_or_else(|| format!("entity {entity_id} does not exist"))?;
    if !entity.has_component("mesh") {
        return Err(format!("entity {entity_id} has no mesh"));
    }

    let mesh = scene.get_entity_component::<Mesh>(entity, "mesh");
    if mesh.vertex_format != VertexFormat::PositionOnly {
        return Err(
            "only position-only meshes (sprites) can be moved; rebuild the mesh instead"
                .to_string(),
        );
    }
    if mesh.array_stride == 0 || mesh.vertex_buffer.size() == 0 {
        return Err("mesh has an empty vertex buffer".to_string());
    }

    let vertex_count = (mesh.vertex_buffer.size() / mesh.array_stride) as usize;
    let mut data = Vec::with_capacity(vertex_count * 3);
    for _ in 0..vertex_count {
        data.extend_from_slice(&[position.x, position.y, position.z]);
    }
    mesh.write_vertices(queue, bytemuck::cast_slice(&data));
    Ok(())
}

/// Resize a live sprite by patching its size uniform.
pub fn set_sprite_size(
    scene: &Scene,
    queue: &wgpu::Queue,
    entity_id: usize,
    width: f32,
    height: f32,
) -> Result<(), String> {
    if !(width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
        return Err(format!("sprite size must be positive, got {width}x{height}"));
    }

    let entity = scene
        .entities
        .get(entity_id)
        .ok_or_else(|| format!("entity {entity_id} does not exist"))?;
    if !entity.has_component("material") {
        return Err(format!("entity {entity_id} has no material"));
    }

    let material = scene.get_entity_component_mut::<Box<dyn MaterialTrait>>(entity, "material");
    let sprite = material
        .as_any()
        .downcast_mut::<SpriteMaterial>()
        .ok_or_else(|| format!("entity {entity_id} is not a sprite"))?;

    queue.write_buffer(
        &sprite.uniform_buffer,
        0,
        bytemuck::cast_slice(&[width, height, 0.0f32, 0.0f32]),
    );
    Ok(())
}

/// Look up the scene's default camera and hand it to `f`, refreshing its GPU
/// uniform afterwards so the change takes effect on the next frame.
pub fn with_default_camera<R>(
    scene: &Scene,
    renderer: &Renderer,
    f: impl FnOnce(&mut PerspectiveCamera) -> R,
) -> Option<R> {
    let camera = scene.get_default_camera()?;
    let camera = camera.as_any().downcast_mut::<PerspectiveCamera>()?;
    let result = f(camera);
    camera.update_bind_group(renderer);
    Some(result)
}
