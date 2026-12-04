use anyhow::*;

/// A GPU texture together with the view and sampler needed to bind it.
///
/// Cheap to clone — the underlying wgpu handles are reference counted — so one
/// decoded image can back many materials.
#[derive(Clone)]
pub struct Texture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub size: wgpu::Extent3d,
}

impl Texture {
    pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

    /// Upload straight RGBA8 pixels — the format every browser decoder and
    /// `image` crate decoder can produce, so the core stays decoder-agnostic.
    pub fn from_rgba8(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        rgba: &[u8],
        label: Option<&str>,
    ) -> Result<Self> {
        let expected = (width as usize) * (height as usize) * 4;
        if rgba.len() < expected {
            bail!(
                "texture `{}` expects {} bytes of RGBA8 data but received {}",
                label.unwrap_or("<unnamed>"),
                expected,
                rgba.len()
            );
        }

        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                aspect: wgpu::TextureAspect::All,
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("texture sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Ok(Self {
            texture,
            view,
            sampler,
            size,
        })
    }

    /// Expand tightly packed RGB8 pixels to RGBA8 and upload them.
    pub fn from_rgb_data(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgb_data: &[u8],
        width: u32,
        height: u32,
        label: &str,
    ) -> Result<Self> {
        let pixel_count = (width as usize) * (height as usize);
        if rgb_data.len() < pixel_count * 3 {
            bail!(
                "texture `{}` expects {} bytes of RGB8 data but received {}",
                label,
                pixel_count * 3,
                rgb_data.len()
            );
        }
        let mut rgba = Vec::with_capacity(pixel_count * 4);
        for pixel in rgb_data[..pixel_count * 3].chunks_exact(3) {
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
        Self::from_rgba8(device, queue, width, height, &rgba, Some(label))
    }

    /// A 1x1 texture filled with a solid colour, used as the default albedo.
    pub fn create_default_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        color: [u8; 4],
    ) -> Result<Self> {
        Self::from_rgba8(device, queue, 1, 1, &color, Some("Default Texture"))
    }

    /// Decode an encoded image (PNG/JPEG/...) with the `image` crate.
    #[cfg(feature = "assets-image")]
    pub fn from_bytes(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bytes: &[u8],
        label: &str,
    ) -> Result<Self> {
        let img = image::load_from_memory(bytes)?;
        Self::from_image(device, queue, &img, Some(label))
    }

    /// Upload an already decoded [`image::DynamicImage`].
    #[cfg(feature = "assets-image")]
    pub fn from_image(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        img: &image::DynamicImage,
        label: Option<&str>,
    ) -> Result<Self> {
        use image::GenericImageView;
        let (width, height) = img.dimensions();
        let rgba = img.to_rgba8();
        Self::from_rgba8(device, queue, width, height, &rgba, label)
    }
}
