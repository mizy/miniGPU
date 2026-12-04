use glam::Vec3;
use wgpu::util::DeviceExt;

use crate::renderer::Renderer;

use super::perspective_camera::{orthographic_matrix, view_matrix, CameraTrait, CameraUniform};
pub struct OrthographicCamera {
    pub config: OrthographicCameraConfig,
    pub buffer: wgpu::Buffer,
    pub bind_index: u32,
}
pub struct OrthographicCameraConfig {
    pub width: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    pub position: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub zoom: f32,
}
impl Default for OrthographicCameraConfig {
    fn default() -> Self {
        Self {
            width: 10.0, // ndc width
            aspect: 1.0,
            near: 0.1,
            far: 1000.0,
            position: Vec3::new(0.0, 0.0, 10.0),
            target: Vec3::new(0.0, 0.0, 0.0),
            up: Vec3::new(0.0, 1.0, 0.0),
            zoom: 1.0,
        }
    }
}

impl OrthographicCamera {
    pub fn new(config: OrthographicCameraConfig, renderer: &Renderer) -> OrthographicCamera {
        let uniform = CameraUniform::new(
            view_matrix(config.position, config.target, config.up),
            orthographic_matrix(
                -config.width / 2.0,
                config.width / 2.0,
                -config.width / 2.0 / config.aspect,
                config.width / 2.0 / config.aspect,
                config.near,
                config.far,
            ),
            config.position,
        );
        let buffer = Self::make_buffer(uniform, renderer);
        let camera = OrthographicCamera {
            config,
            bind_index: 0,
            buffer,
        };
        camera
    }

    fn make_buffer(uniform: CameraUniform, renderer: &Renderer) -> wgpu::Buffer {
        let device = &renderer.device;
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Camera Buffer"),
            contents: bytemuck::cast_slice(&[uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        camera_buffer
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.config.zoom = zoom;
    }
}

impl CameraTrait for OrthographicCamera {
    fn update_bind_group(&mut self, renderer: &Renderer) {
        let zoom = self.config.zoom;
        let width = self.config.width * zoom;
        let height = width / self.config.aspect;
        let uniform = CameraUniform::new(
            view_matrix(self.config.position, self.config.target, self.config.up),
            orthographic_matrix(
                -width / 2.0,
                width / 2.0,
                -height / 2.0,
                height / 2.0,
                self.config.near,
                self.config.far,
            ),
            self.config.position,
        );
        renderer
            .queue
            .write_buffer(&self.buffer, 0, bytemuck::cast_slice(&[uniform]))
    }

    fn get_bind_index(&self) -> u32 {
        self.bind_index
    }

    fn get_buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn set_aspect(&mut self, aspect: f32, renderer: &Renderer) {
        self.config.aspect = aspect;
        self.update_bind_group(renderer);
    }

    fn get_type(&self) -> String {
        "orthographic".to_string()
    }
}
