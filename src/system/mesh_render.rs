use wgpu::{CommandEncoder, StoreOp};

use crate::{
    components::{
        instance::Instance, lights::light::LightTrait, material::MaterialTrait, mesh::Mesh,
    },
    entity::Entity,
    renderer::Renderer,
    scene::Scene,
};

use super::system::System;

/// The per-frame "environment" bind group (group 1): default camera uniform and
/// every light uniform in the scene.
pub struct EnvBindGroup {
    pub bind_group: wgpu::BindGroup,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub index: u32,
}

pub struct RenderOptions<'a> {
    entities: &'a Vec<Entity>,
    renderer: &'a Renderer,
    scene: &'a Scene,
    render_pass: wgpu::RenderPass<'a>,
    env_pipeline_layouts: Vec<Option<&'a wgpu::BindGroupLayout>>,
    env_bind_groups: &'a Vec<EnvBindGroup>,
}

/// The default system: draws every entity that owns both a `mesh` and a
/// `material` component.
pub struct MeshRender {}

impl System for MeshRender {
    fn update(
        &self,
        renderer: &Renderer,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        scene: &Scene,
    ) {
        Self::render(encoder, view, scene, renderer);
    }
}

const ENV_BIND_GROUP_INDEX: u32 = 1;

impl MeshRender {
    fn collect_light_bindings(
        scene: &Scene,
    ) -> (Vec<wgpu::BindGroupLayoutEntry>, Vec<wgpu::BindGroupEntry<'_>>) {
        let mut bind_group_layout_entries: Vec<wgpu::BindGroupLayoutEntry> = vec![];
        let mut bind_group_entries: Vec<wgpu::BindGroupEntry<'_>> = vec![];
        let mut seen_bindings = std::collections::HashSet::new();

        scene.entities.iter().for_each(|entity| {
            if !entity.has_component("light") {
                return;
            }

            let light = scene.get_entity_component::<Box<dyn LightTrait>>(entity, "light");
            let light_binding_index = light.get_bind_index();

            if !seen_bindings.insert(light_binding_index) {
                return;
            }

            bind_group_layout_entries.push(wgpu::BindGroupLayoutEntry {
                binding: light_binding_index,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            });

            bind_group_entries.push(wgpu::BindGroupEntry {
                binding: light_binding_index,
                resource: light.get_buffer().as_entire_binding(),
            });
        });

        (bind_group_layout_entries, bind_group_entries)
    }

    fn get_env_bind_groups(scene: &Scene, renderer: &Renderer) -> Vec<EnvBindGroup> {
        let device = &renderer.device;
        let mut bind_group_layout_entries: Vec<wgpu::BindGroupLayoutEntry> = vec![];
        let mut bind_group_entries: Vec<wgpu::BindGroupEntry<'_>> = vec![];

        // Camera + lights are merged into one bind group at fixed index 1, so
        // materials can keep group 0 for themselves.
        if let Some(camera) = scene.get_default_camera() {
            bind_group_layout_entries.push(wgpu::BindGroupLayoutEntry {
                binding: camera.get_bind_index(),
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            });
            bind_group_entries.push(wgpu::BindGroupEntry {
                binding: camera.get_bind_index(),
                resource: camera.get_buffer().as_entire_binding(),
            });
        }

        let (light_layout_entries, light_bind_entries) = Self::collect_light_bindings(scene);
        bind_group_layout_entries.extend(light_layout_entries);
        bind_group_entries.extend(light_bind_entries);

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Environment Bind Group Layout"),
            entries: &bind_group_layout_entries,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Environment Bind Group"),
            layout: &bind_group_layout,
            entries: &bind_group_entries,
        });

        vec![EnvBindGroup {
            bind_group,
            bind_group_layout,
            index: ENV_BIND_GROUP_INDEX,
        }]
    }

    pub fn render(
        encoder: &mut CommandEncoder,
        view: &wgpu::TextureView,
        scene: &Scene,
        renderer: &Renderer,
    ) {
        let env_bind_groups = Self::get_env_bind_groups(scene, renderer);
        let env_pipeline_layouts: Vec<Option<&wgpu::BindGroupLayout>> = env_bind_groups
            .iter()
            .map(|env_bind_group| Some(&env_bind_group.bind_group_layout))
            .collect();

        let render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(scene.background_color),
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &renderer.depth_texture.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        Self::iter_entities(RenderOptions {
            entities: &scene.entities,
            renderer,
            scene,
            render_pass,
            env_pipeline_layouts,
            env_bind_groups: &env_bind_groups,
        });
    }

    pub fn iter_entities(option: RenderOptions) {
        let RenderOptions {
            entities,
            renderer,
            scene,
            mut render_pass,
            env_pipeline_layouts,
            env_bind_groups,
        } = option;

        for entity in entities {
            if !entity.has_component("mesh") || !entity.has_component("material") {
                continue;
            }

            let mut env_vertex_buffer_layout: Vec<wgpu::VertexBufferLayout> = Vec::new();
            let mut instance_len = 1;

            let mesh = scene.get_entity_component::<Mesh>(entity, "mesh");
            let material = scene.get_entity_component::<Box<dyn MaterialTrait>>(entity, "material");
            let material_mut =
                scene.get_entity_component_mut::<Box<dyn MaterialTrait>>(entity, "material");

            render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            env_vertex_buffer_layout.push(mesh.get_buffer_layout());

            if entity.has_component("instance") {
                let instance = scene.get_entity_component::<Instance>(entity, "instance");
                render_pass.set_vertex_buffer(
                    Instance::get_buffer_index(),
                    instance.buffer.slice(..),
                );
                env_vertex_buffer_layout.push(Instance::get_buffer_layout());
                instance_len = instance.data.len() as u32;
            }

            render_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

            for env_bind_group in env_bind_groups {
                render_pass.set_bind_group(env_bind_group.index, &env_bind_group.bind_group, &[]);
            }

            render_pass.set_bind_group(0, material.get_bind_group(), &[]);
            render_pass.set_pipeline(material_mut.get_render_pipeline(
                renderer,
                &env_pipeline_layouts,
                env_vertex_buffer_layout,
            ));

            render_pass.draw_indexed(0..mesh.num_indices, 0, 0..instance_len);
        }
    }
}
