//! Built-in shader snippets addressable from WGSL via `#include <Name>`.
//!
//! A plain lookup function keeps the engine free of `lazy_static`/`once_cell`
//! and lets `include_str!` embed the sources directly in the binary.
//!
//! An unknown name is a hard `panic!` in `components::materials::shader` rather
//! than a silent no-op — a typo'd include would otherwise be invisible.
//!
//! Note the asymmetry: `CameraUniform` and `VertexStruct` emit the struct only,
//! so a shader still has to declare its own binding
//! (`@group(1) @binding(0) var<uniform> camera: CameraUniform;`). `LightStruct`
//! emits struct *and* binding, because the light slot is not configurable.

pub fn get_shader_lib(name: &str) -> Option<&'static str> {
    match name {
        "CameraUniform" => Some(include_str!("shaderlibs/camera_uniform.wgsl")),
        "VertexStruct" => Some(include_str!("shaderlibs/vertexstruct.wgsl")),
        "LightStruct" => Some(include_str!("shaderlibs/lightstruct.wgsl")),
        _ => None,
    }
}

/// A complete shader for drawing a textured mesh once per instance.
///
/// Ships with the engine because the alternative — every user writing their own
/// — means every user independently discovering that the UV is at `@location(2)`
/// and the instance matrix at locations 5..8. Pair it with
/// [`Instance`](crate::components::instance::Instance) and a
/// [`VertexFormat::PositionTexture`](crate::components::mesh::VertexFormat)
/// mesh.
pub const INSTANCE_TEXTURED_SHADER: &str = include_str!("shaders/instance.wgsl");
