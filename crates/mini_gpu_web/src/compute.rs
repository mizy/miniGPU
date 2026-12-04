//! A compute-shader demo that deliberately bypasses the engine.
//!
//! `examples/compute.rs` makes the same point on the desktop: sometimes you just
//! want a `wgpu::Device` and nothing else. This is the browser version, and the
//! *readback* is the part that genuinely differs between the two targets.
//!
//! On native, `examples/compute.rs` blocks:
//!
//! ```ignore
//! slice.map_async(MapMode::Read, move |r| sender.send(r));
//! device.poll(PollType::wait_indefinitely());   // blocks the thread
//! ```
//!
//! On the web that deadlocks. The callback can only run once the browser's event
//! loop turns, and returning to the event loop is exactly what a blocked thread
//! cannot do. `device.poll` on the wasm backend does not block at all, so the
//! channel would simply never receive.
//!
//! The fix is to hand the callback a promise resolver and `await` it. That
//! yields to the browser, the callback fires, and the future completes.

use js_sys::Promise;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use wgpu::util::DeviceExt;

const SHADER: &str = include_str!("../shaders/fill_indices.wgsl");

/// Number of `u32`s the shader's storage buffer holds.
const CAPACITY: usize = 1024;

/// Run the compute shader on a scratch device and return the first `count` values.
///
/// Static and engine-free on purpose: it mirrors `examples/compute.rs`, and
/// taking `&mut self` across an `await` would let JavaScript re-enter the engine
/// mid-dispatch.
///
/// The expected result is `[0, 1, 2, … count - 1]`.
#[wasm_bindgen(js_name = runComputeDemo)]
pub async fn run_compute_demo(count: u32) -> Result<Vec<u32>, JsValue> {
    let count = count.clamp(1, CAPACITY as u32) as usize;

    let instance = wgpu::Instance::default();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .map_err(|error| JsValue::from_str(&format!("no suitable adapter: {error}")))?;

    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("compute demo device"),
            ..Default::default()
        })
        .await
        .map_err(|error| JsValue::from_str(&format!("could not create a device: {error}")))?;

    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("compute shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });

    // The whole buffer is allocated even when `count` is smaller: the shader's
    // array is a fixed 1024, so the binding has to be that size.
    let storage = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("compute storage"),
        contents: bytemuck::cast_slice(&vec![0u32; CAPACITY]),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("compute bind group layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new((CAPACITY * 4) as u64),
            },
            count: None,
        }],
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("compute bind group"),
        layout: &bind_group_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: storage.as_entire_binding(),
        }],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("compute pipeline layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("compute pipeline"),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("staging"),
        size: (CAPACITY * 4) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("compute encoder"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("compute pass"),
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        // One workgroup covers 8 invocations.
        pass.dispatch_workgroups(count.div_ceil(8) as u32, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&storage, 0, &staging, 0, staging.size());
    queue.submit(Some(encoder.finish()));

    await_map(&staging).await?;

    let values = {
        let view = staging
            .slice(..)
            .get_mapped_range()
            .map_err(|error| JsValue::from_str(&format!("could not map the staging buffer: {error}")))?;
        bytemuck::cast_slice::<u8, u32>(&view)[..count].to_vec()
    };

    staging.unmap();
    Ok(values)
}

/// `BufferSlice::map_async`, bridged to a promise.
///
/// The resolvers are handed to the wgpu callback, so awaiting the promise is what
/// lets the browser deliver that callback in the first place. A failure rejects
/// rather than resolving with a sentinel — an earlier draft resolved with `false`
/// on error and then checked `as_bool()`, which silently treated a string payload
/// as success.
async fn await_map(buffer: &wgpu::Buffer) -> Result<(), JsValue> {
    let slice = buffer.slice(..);

    let promise = Promise::new(&mut move |resolve, reject| {
        slice.map_async(wgpu::MapMode::Read, move |result| match result {
            Ok(()) => {
                let _ = resolve.call1(&JsValue::UNDEFINED, &JsValue::UNDEFINED);
            }
            Err(error) => {
                let _ = reject.call1(
                    &JsValue::UNDEFINED,
                    &JsValue::from_str(&format!("map_async failed: {error}")),
                );
            }
        });
    });

    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|error| JsValue::from_str(&format!("the staging buffer could not be mapped: {error:?}")))
}
