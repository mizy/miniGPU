// Layout must match `DirectionalLightUniform` in Rust:
//   direction: vec3<f32>  @0
//   color:     vec4<f32>  @16   (16-byte aligned, hence the implicit pad)
//   intensity: f32        @32
//
// Unlike `CameraUniform`/`VertexStruct` — which ship the struct only — this one
// carries its binding too, because the light slot in the environment bind group
// is fixed by the engine (`DirectionalLight::bind_index`).
struct DirectionLight{
    direction: vec3<f32>,
    color: vec4<f32>,
    intensity: f32,
}

@group(1) @binding(1) var<uniform> direction_light: DirectionLight;
