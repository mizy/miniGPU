//! Per-instance transform + texture. This is the shader
//! [`crate::components::materials::shaderlib::INSTANCE_TEXTURED_SHADER`] exposes.
//!
//! Requires a `VertexFormat::PositionTexture` mesh — note that the UV lands on
//! `@location(2)`, not `@location(1)`; location 1 is reserved for the normal in
//! every interleaved layout the engine builds. It also requires an
//! `Instance` component, whose four `mat4` columns arrive at locations 5..8.
//!
//! The `CameraUniform` include emits the struct only, so the binding is declared
//! here by hand — that pairing is easy to forget and costs a confusing
//! `unresolved value 'camera'` at pipeline creation.

#include <CameraUniform>

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(2) tex_coord: vec2<f32>,
}

struct InstanceInput {
    @location(5) model_0: vec4<f32>,
    @location(6) model_1: vec4<f32>,
    @location(7) model_2: vec4<f32>,
    @location(8) model_3: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
}

@group(1) @binding(0) var<uniform> camera: CameraUniform;
@group(0) @binding(0) var t_diffuse: texture_2d<f32>;
@group(0) @binding(1) var s_diffuse: sampler;

@vertex
fn vs_main(model: VertexInput, instance: InstanceInput) -> VertexOutput {
    let model_matrix = mat4x4<f32>(
        instance.model_0,
        instance.model_1,
        instance.model_2,
        instance.model_3,
    );

    var out: VertexOutput;
    out.tex_coord = model.tex_coord;
    out.clip_position = camera.view_projection * model_matrix * vec4<f32>(model.position, 1.0);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(t_diffuse, s_diffuse, in.tex_coord);
}
