use wgpu::{util::DeviceExt, BlendState, ShaderModuleDescriptor, ShaderSource};

use crate::{
    components::material::MaterialTrait,
    renderer::Renderer,
    utils::texture::{self, Texture},
};

use super::shader::ShaderParser;

pub struct SpriteMaterial {
    pipeline: Option<wgpu::RenderPipeline>,
    pub bind_group: wgpu::BindGroup,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub shader_module: wgpu::ShaderModule,
    pub texture: texture::Texture,
    pub config: SpriteMaterialConfig,
    pub uniform_buffer: wgpu::Buffer,
}

/// Configuration for [`SpriteMaterial`].
pub struct SpriteMaterialConfig {
    /// Quad width, in **view-space units** — the same units as the camera's
    /// distance, so a sprite of width `1.0` is one world unit across.
    pub width: f32,
    /// Quad height, in the same units as `width`. Defaults to the texture's
    /// aspect ratio when zero.
    pub height: f32,
    /// Whether to apply a radial SDF alpha cutoff, turning the quad into a disc.
    ///
    /// **Currently inert.** `sprite.wgsl` computes the SDF and discards outside
    /// it unconditionally, with no `#ifdef` tied to this field, so `sprite.rs`
    /// and `graph.rs` both set `radial: true` and get no different pipeline than
    /// `radial: false` would. Kept because it documents the intent; wire it to a
    /// define when a square-cut sprite is actually needed.
    pub radial: bool,
    /// Whether the sprite shrinks with distance the way a world-space object
    /// does.
    ///
    /// `true` (the default) keeps the quad at the sprite's own depth, so it
    /// attenuates normally. `false` collapses the quad onto the camera plane,
    /// which pins it to a constant screen size.
    ///
    /// Note the shader-level trap: this inserts the `SIZE_ATTENUATION` define,
    /// and `SIZE_ATTENUATION` in `sprite.wgsl` is the branch that *disables*
    /// attenuation. The double negative is why the flag is negated below — the
    /// behaviour is right, the macro name is not.
    pub size_attenuation: bool,
    /// A replacement vertex/fragment shader. When `None`, the built-in
    /// `sprite.wgsl` is used.
    pub shader: Option<String>,
    /// Pipeline name, for debugging.
    pub name: String,
    /// The sprite texture. [`SpriteMaterial::new`] unwraps this, so it is
    /// required in practice even though the type allows `None`.
    pub texture: Option<Texture>,
}
impl Default for SpriteMaterialConfig {
    fn default() -> Self {
        SpriteMaterialConfig {
            name: "Sprite".to_string(),
            width: 0.0,
            height: 0.0,
            radial: false,
            shader: None,
            texture: None,
            size_attenuation: true,
        }
    }
}

/// A material is a shader and its associated data.
/// use vs_main and fs_main as the entry points for the vertex and fragment shaders.

impl MaterialTrait for SpriteMaterial {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn get_name(&self) -> &str {
        "Sprite"
    }

    fn get_bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }
    fn get_render_pipeline(
        &mut self,
        renderer: &Renderer,
        env_pipeline_layouts: &[Option<&wgpu::BindGroupLayout>],
        env_vertex_buffer_layout: Vec<wgpu::VertexBufferLayout>,
    ) -> &wgpu::RenderPipeline {
        if self.pipeline.is_none() {
            self.pipeline = Some(crate::components::material::build_render_pipeline(
                &renderer.device,
                "Render Pipeline Sprite",
                &self.shader_module,
                renderer.swapchain_format,
                Some(BlendState::ALPHA_BLENDING),
                wgpu::PrimitiveTopology::TriangleList,
                &self.bind_group_layout,
                env_pipeline_layouts,
                env_vertex_buffer_layout,
            ));
        }
        self.pipeline.as_ref().unwrap()
    }
}

impl SpriteMaterial {
    pub fn new(mut config: SpriteMaterialConfig, renderer: &Renderer) -> SpriteMaterial {
        let device = &renderer.device;
        let shader_text = {
            if let Some(s) = config.shader.clone() {
                s
            } else {
                let mut shader_parser = ShaderParser::new();
                if !config.size_attenuation {
                    shader_parser
                        .defines
                        .insert("SIZE_ATTENUATION".to_string(), "true".to_string());
                }
                shader_parser
                    .parse_shader(include_str!("./shaders/sprite.wgsl"))
                    .to_string()
            }
        };
        let shader_module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Shader Module"),
            source: ShaderSource::Wgsl(shader_text.into()),
        });
        let texture = config.texture.unwrap();
        if config.width == 0. {
            config.width = texture.size.width as f32;
        }
        if config.height == 0. {
            config.height = texture.size.height as f32;
        }
        config.texture = None; // cause texture has been moved to texture

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // uniform config
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
            label: Some("texture_bind_group_layout"),
        });

        // `size` is declared as a vec3 in WGSL, which is 16-byte aligned; pad
        // the buffer so the binding size is valid on every backend.
        let uniform_buffer = Self::create_uniform_buffer(
            device,
            &[config.width as f32, config.height as f32, 0., 0.],
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&texture.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniform_buffer,
                        offset: 0,
                        size: None,
                    }),
                },
            ],
            label: Some("diffuse_bind_group"),
        });

        SpriteMaterial {
            pipeline: None,
            shader_module,
            bind_group,
            bind_group_layout,
            uniform_buffer,
            texture,
            config,
        }
    }

    pub fn create_uniform_buffer(device: &wgpu::Device, uniforms: &[f32]) -> wgpu::Buffer {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Sprite Size Uniform Buffer"),
            contents: bytemuck::cast_slice(uniforms),
            // COPY_DST so `set_sprite_size` can resize a live sprite.
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }
}
