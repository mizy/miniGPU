use crate::renderer::Renderer;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VertexFormat {
    PositionOnly,          // position (xyz)
    PositionTexture,       // position + uv (xyz, uv)
    PositionNormal,        // position + normal (xyz, xyz)
    PositionNormalTexture, // position + normal + uv (xyz, xyz, uv)
    Custom,                // attributes supplied via `set_custom_attributes`
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct VertexPositionNormal {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct VertexPositionNormalTexture {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tex_coords: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct VertexPositionTexture {
    pub position: [f32; 3],
    pub tex_coords: [f32; 2],
}

/// GPU index/vertex buffers plus the vertex layout they must be bound with.
///
/// The layout is derived on demand from `vertex_attributes`, so the mesh owns
/// no self-referential data and can be moved freely.
pub struct Mesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub num_indices: u32,
    pub vertex_format: VertexFormat,
    pub vertex_attributes: Vec<wgpu::VertexAttribute>,
    pub array_stride: wgpu::BufferAddress,
    pub topology: wgpu::PrimitiveTopology,
}

impl Mesh {
    pub fn new(
        vertices_contents: &[u8],
        indices: Vec<u32>,
        format: VertexFormat,
        renderer: &Renderer,
    ) -> Mesh {
        let vertex_buffer = renderer
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Vertex Buffer"),
                contents: vertices_contents,
                // COPY_DST lets callers stream new vertex data in later
                // (moving a sprite without rebuilding the whole mesh).
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });

        let index_buffer = renderer
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Index Buffer"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            });

        let (vertex_attributes, array_stride) = Self::create_vertex_attributes(format);

        Mesh {
            vertex_buffer,
            index_buffer,
            vertex_format: format,
            vertex_attributes,
            array_stride: array_stride as wgpu::BufferAddress,
            topology: wgpu::PrimitiveTopology::TriangleList,
            num_indices: indices.len() as u32,
        }
    }

    pub fn new_position_only(vertices: Vec<f32>, indices: Vec<u32>, renderer: &Renderer) -> Mesh {
        Self::new(
            bytemuck::cast_slice(&vertices),
            indices,
            VertexFormat::PositionOnly,
            renderer,
        )
    }

    fn create_vertex_attributes(format: VertexFormat) -> (Vec<wgpu::VertexAttribute>, usize) {
        let attr = |offset: usize, shader_location: u32, format: wgpu::VertexFormat| {
            wgpu::VertexAttribute {
                offset: offset as wgpu::BufferAddress,
                shader_location,
                format,
            }
        };

        match format {
            VertexFormat::PositionOnly => (
                vec![attr(0, 0, wgpu::VertexFormat::Float32x3)],
                12,
            ),
            VertexFormat::PositionTexture => (
                vec![
                    attr(0, 0, wgpu::VertexFormat::Float32x3),
                    attr(12, 2, wgpu::VertexFormat::Float32x2),
                ],
                20,
            ),
            VertexFormat::PositionNormal => (
                vec![
                    attr(0, 0, wgpu::VertexFormat::Float32x3),
                    attr(12, 1, wgpu::VertexFormat::Float32x3),
                ],
                24,
            ),
            VertexFormat::PositionNormalTexture => (
                vec![
                    attr(0, 0, wgpu::VertexFormat::Float32x3),
                    attr(12, 1, wgpu::VertexFormat::Float32x3),
                    attr(24, 2, wgpu::VertexFormat::Float32x2),
                ],
                32,
            ),
            VertexFormat::Custom => (Vec::new(), 0),
        }
    }

    /// Replace the vertex layout with a hand-written one (`VertexFormat::Custom`).
    pub fn set_custom_attributes(&mut self, attributes: Vec<wgpu::VertexAttribute>, stride: usize) {
        self.vertex_attributes = attributes;
        self.vertex_format = VertexFormat::Custom;
        self.array_stride = stride as wgpu::BufferAddress;
    }

    /// Build the layout to bind at vertex buffer slot 0.
    pub fn get_buffer_layout(&self) -> wgpu::VertexBufferLayout<'_> {
        wgpu::VertexBufferLayout {
            array_stride: self.array_stride,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &self.vertex_attributes,
        }
    }

    pub fn get_vertex_format(&self) -> VertexFormat {
        self.vertex_format
    }

    /// Overwrite the vertex buffer contents.
    ///
    /// The buffer is created with `COPY_DST`, so this is the cheap way to move
    /// or resize geometry without rebuilding the entity.
    pub fn write_vertices(&self, queue: &wgpu::Queue, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let byte_len = bytes.len() as u64;
        if byte_len > self.vertex_buffer.size() {
            // Silently truncating would corrupt the draw; surface it instead.
            log::warn!(
                "write_vertices got {} bytes but the buffer only holds {} — ignoring",
                byte_len,
                self.vertex_buffer.size()
            );
            return;
        }
        queue.write_buffer(&self.vertex_buffer, 0, bytes);
    }
}
