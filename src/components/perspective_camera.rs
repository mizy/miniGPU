use std::any::Any;

use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::renderer::Renderer;

/// Right-handed Y-up view matrix. glam 0.34 moved these helpers into the
/// `camera` module.
#[inline]
pub(crate) fn view_matrix(eye: Vec3, center: Vec3, up: Vec3) -> Mat4 {
    glam::camera::rh::view::look_at_mat4(eye, center, up)
}

/// Right-handed perspective projection with wgpu's NDC convention
/// (Z in `[0, 1]`, Y up) — glam calls this the `directx` convention.
#[inline]
pub(crate) fn perspective_matrix(fov_radians: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    glam::camera::rh::proj::directx::perspective(fov_radians, aspect, near, far)
}

/// Right-handed orthographic projection for wgpu's NDC convention.
#[inline]
pub(crate) fn orthographic_matrix(
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
    near: f32,
    far: f32,
) -> Mat4 {
    glam::camera::rh::proj::directx::orthographic(left, right, bottom, top, near, far)
}

pub struct PerspectiveCamera {
    pub config: PerspectiveCameraConfig,
    pub buffer: wgpu::Buffer,
}
pub struct PerspectiveCameraConfig {
    pub position: Vec3,
    pub target: Vec3,
    pub fov: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    pub up: Vec3,
    pub bind_index: u32,
}
impl PerspectiveCameraConfig {
    pub fn default() -> Self {
        Self {
            position: Vec3::new(0., 1., 1.),
            target: Vec3::new(0., 0., 0.),
            fov: 90.,
            aspect: 1.,
            near: 0.1,
            far: 10000.,
            up: Vec3::new(0., 1., 0.),
            bind_index: 0,
        }
    }
}

impl PerspectiveCamera {
    pub fn new(config: PerspectiveCameraConfig, renderer: &Renderer) -> PerspectiveCamera {
        let uniform = CameraUniform::new(
            view_matrix(config.position, config.target, config.up),
            perspective_matrix(
                config.fov.to_radians(),
                config.aspect,
                config.near,
                config.far,
            ),
            config.position,
        );
        let buffer = Self::make_buffer(uniform, renderer);
        let camera = PerspectiveCamera { config, buffer };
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
}

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    view_projection: [[f32; 4]; 4],
    projection_matrix: [[f32; 4]; 4],
    view_matrix: [[f32; 4]; 4],
    position: [f32; 4],
}
impl CameraUniform {
    pub fn new(view: Mat4, projection: Mat4, position: Vec3) -> Self {
        Self {
            view_projection: (projection * view).to_cols_array_2d(),
            projection_matrix: projection.to_cols_array_2d(),
            view_matrix: view.to_cols_array_2d(),
            position: [position.x, position.y, position.z, 1.],
        }
    }
}

pub trait CameraTrait {
    fn get_bind_index(&self) -> u32;
    fn get_buffer(&self) -> &wgpu::Buffer;
    fn update_bind_group(&mut self, renderer: &Renderer);
    fn as_any(&mut self) -> &mut dyn Any;
    fn get_type(&self) -> String;
    fn set_aspect(&mut self, aspect: f32, renderer: &Renderer);
}

impl CameraTrait for PerspectiveCamera {
    fn update_bind_group(&mut self, renderer: &Renderer) {
        let uniform = CameraUniform::new(
            view_matrix(self.config.position, self.config.target, self.config.up),
            perspective_matrix(
                self.config.fov.to_radians(),
                self.config.aspect,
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
        self.config.bind_index
    }

    fn get_buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn set_aspect(&mut self, aspect: f32, renderer: &Renderer) {
        self.config.aspect = aspect;
        self.update_bind_group(renderer);
    }

    fn get_type(&self) -> String {
        "perspective".to_string()
    }
}
