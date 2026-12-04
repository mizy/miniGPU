//! Image decoding and fetching.
//!
//! Decoding is delegated to the browser (`createImageBitmap` + a 2D canvas)
//! rather than to a Rust decoder crate — that keeps this wasm module small and
//! supports every format the browser itself supports (PNG, JPEG, WebP, AVIF…).

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// Decoded, tightly packed RGBA8 pixels.
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Fetch a URL and decode it into RGBA8 pixels.
pub async fn fetch_rgba(url: &str) -> Result<DecodedImage, JsValue> {
    let bytes = fetch_bytes(url).await?;
    decode_encoded(&bytes).await
}

/// Decode encoded image bytes (PNG/JPEG/WebP/…) into RGBA8 pixels.
pub async fn decode_encoded(bytes: &[u8]) -> Result<DecodedImage, JsValue> {
    let uint8 = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&uint8);

    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/octet-stream");
    let blob =
        web_sys::Blob::new_with_u8_slice_sequence_and_options(parts.as_ref(), &options)?;

    let bitmap = create_bitmap(&blob).await?;
    bitmap_to_rgba(&bitmap)
}

async fn fetch_bytes(url: &str) -> Result<Vec<u8>, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no global `window`"))?;
    let response = JsFuture::from(window.fetch_with_str(url)).await?;
    let response: web_sys::Response = response.dyn_into()?;

    if !response.ok() {
        return Err(JsValue::from_str(&format!(
            "fetch(`{url}`) returned HTTP {}",
            response.status()
        )));
    }

    let buffer = JsFuture::from(response.array_buffer()?).await?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

async fn create_bitmap(blob: &web_sys::Blob) -> Result<web_sys::ImageBitmap, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no global `window`"))?;
    let bitmap = JsFuture::from(window.create_image_bitmap_with_blob(blob)?).await?;
    bitmap.dyn_into()
}

/// Read an `ImageBitmap` back out as RGBA8.
///
/// Note on alpha: the 2D canvas backing store is premultiplied, so a
/// premultiply/un-premultiply round trip happens here and semi-transparent
/// pixels lose a little precision. Fully opaque images are unaffected. The
/// alternative — `Queue::copy_external_image_to_texture` straight from the
/// bitmap — avoids the round trip and is the natural upgrade if crisp sprite
/// edges ever matter more than code size.
fn bitmap_to_rgba(bitmap: &web_sys::ImageBitmap) -> Result<DecodedImage, JsValue> {
    let width = bitmap.width();
    let height = bitmap.height();
    if width == 0 || height == 0 {
        return Err(JsValue::from_str("decoded image has zero size"));
    }

    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no global `window`"))?;
    let document = window
        .document()
        .ok_or_else(|| JsValue::from_str("no global `document`"))?;

    // A throwaway canvas is the portable way to read pixels back out of an
    // ImageBitmap (OffscreenCanvas is not available everywhere yet).
    let canvas: web_sys::HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
    canvas.set_width(width);
    canvas.set_height(height);

    let context: web_sys::CanvasRenderingContext2d = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("could not acquire a 2D canvas context"))?
        .dyn_into()?;
    context.draw_image_with_image_bitmap(bitmap, 0.0, 0.0)?;

    let image_data =
        context.get_image_data(0, 0, width as i32, height as i32)?;

    Ok(DecodedImage {
        width,
        height,
        rgba: image_data.data().to_vec(),
    })
}
