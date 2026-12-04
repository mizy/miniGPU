use crate::{components::material::MaterialTrait, renderer::Renderer};

pub struct PBRMaterial {
    pub pipeline: Option<wgpu::RenderPipeline>,
    pub shader_module: wgpu::ShaderModule,
    pub bind_group: wgpu::BindGroup,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub config: PBRMaterialConfig,
}

pub struct PBRMaterialConfig {}

impl MaterialTrait for PBRMaterial {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn get_name(&self) -> &str {
        "image"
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
                "Render Pipeline",
                &self.shader_module,
                renderer.swapchain_format,
                None,
                wgpu::PrimitiveTopology::TriangleList,
                &self.bind_group_layout,
                env_pipeline_layouts,
                env_vertex_buffer_layout,
            ));
        }
        self.pipeline.as_ref().unwrap()
    }
}
