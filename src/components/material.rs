use std::borrow::Cow;
use wgpu::{util::DeviceExt, *};

use crate::{renderer::Renderer, utils::depth_texture};

/// Builds the render pipeline shared by every material type.
///
/// All of the wgpu-version-specific plumbing (bind group layout slots, entry
/// point naming, vertex buffer option list) lives here so the individual
/// materials stay declarative.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_render_pipeline<'a>(
    device: &wgpu::Device,
    label: &str,
    shader_module: &'a wgpu::ShaderModule,
    target_format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    topology: wgpu::PrimitiveTopology,
    material_layout: &'a wgpu::BindGroupLayout,
    env_layouts: &[Option<&'a wgpu::BindGroupLayout>],
    vertex_buffers: Vec<wgpu::VertexBufferLayout<'a>>,
) -> wgpu::RenderPipeline {
    // Group 0 is always the material's own bind group, group 1+ are the
    // engine-provided environment groups.
    let mut bind_group_layouts: Vec<Option<&wgpu::BindGroupLayout>> = Vec::with_capacity(
        1 + env_layouts.len(),
    );
    bind_group_layouts.push(Some(material_layout));
    bind_group_layouts.extend_from_slice(env_layouts);

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Pipeline Layout"),
        bind_group_layouts: &bind_group_layouts,
        immediate_size: 0,
    });

    let buffers: Vec<Option<wgpu::VertexBufferLayout>> =
        vertex_buffers.into_iter().map(Some).collect();

    let strip_index_format = if topology == wgpu::PrimitiveTopology::TriangleStrip {
        Some(wgpu::IndexFormat::Uint32)
    } else {
        None
    };

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader_module,
            entry_point: Some("vs_main"),
            buffers: &buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader_module,
            entry_point: Some("fs_main"),
            targets: &[Some(ColorTargetState {
                format: target_format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology,
            strip_index_format,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: Some(depth_texture::get_default_depth_stencil()),
        multisample: wgpu::MultisampleState {
            count: 1,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

pub struct Material {
    pub pipeline: Option<wgpu::RenderPipeline>,
    pub bind_group: wgpu::BindGroup,
    pub shader_module: wgpu::ShaderModule,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub config: MaterialConfig,
}

pub struct MaterialConfig {
    pub shader: String,
    pub topology: wgpu::PrimitiveTopology,
    pub uniforms: Vec<f32>,
}

impl MaterialTrait for Material {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn get_name(&self) -> &str {
        "Material"
    }

    fn get_bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    fn get_render_pipeline(
        &mut self,
        renderer: &Renderer,
        env_pipeline_layouts: &[Option<&BindGroupLayout>],
        env_vertex_buffer_layout: Vec<VertexBufferLayout>,
    ) -> &wgpu::RenderPipeline {
        if self.pipeline.is_none() {
            self.pipeline = Some(build_render_pipeline(
                &renderer.device,
                "Render Pipeline Material",
                &self.shader_module,
                renderer.swapchain_format,
                Some(BlendState::ALPHA_BLENDING),
                self.config.topology,
                &self.bind_group_layout,
                env_pipeline_layouts,
                env_vertex_buffer_layout,
            ));
        }
        self.pipeline.as_ref().unwrap()
    }
}

impl Material {
    pub fn new(config: MaterialConfig, renderer: &Renderer) -> Material {
        let device = &renderer.device;
        let shader_module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Shader Module"),
            source: ShaderSource::Wgsl(Cow::Borrowed(&config.shader)),
        });
        let bind_group_layout = Material::create_bind_group_layout(device);
        let bind_group = Material::create_bind_group(device, &config.uniforms, &bind_group_layout);

        Material {
            config,
            pipeline: None,
            shader_module,
            bind_group_layout,
            bind_group,
        }
    }

    pub fn create_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
            label: Some("fragment_bind_group_layout"),
        })
    }

    pub fn create_uniform_buffer(device: &wgpu::Device, uniforms: &[f32]) -> wgpu::Buffer {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Uniform Buffer"),
            contents: bytemuck::cast_slice(uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        })
    }

    pub fn create_bind_group(
        device: &wgpu::Device,
        uniforms: &[f32],
        bind_group_layout: &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroup {
        let uniform_buffer = Material::create_uniform_buffer(device, uniforms);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bind Group"),
            layout: bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        })
    }
}

pub trait MaterialTrait {
    fn get_name(&self) -> &str;
    fn get_bind_group(&self) -> &wgpu::BindGroup;
    fn get_render_pipeline(
        &mut self,
        renderer: &Renderer,
        env_pipeline_layouts: &[Option<&BindGroupLayout>],
        env_vertex_buffer_layout: Vec<VertexBufferLayout>,
    ) -> &wgpu::RenderPipeline;
    fn as_any(&mut self) -> &mut dyn std::any::Any;
}
