//! Platform-agnostic asset fetching.
//!
//! * native  → filesystem
//! * wasm    → browser `fetch` (no HTTP client crate needed, which keeps the
//!   wasm bundle small)

use super::texture::Texture;

/// Fetch a UTF-8 text asset (`.obj`, `.mtl`, `.gltf`, ...).
pub async fn load_string(file_name: &str) -> anyhow::Result<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let bytes = fetch_bytes(file_name).await?;
        Ok(String::from_utf8(bytes)?)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Ok(std::fs::read_to_string(file_name)?)
    }
}

/// Fetch a binary asset.
pub async fn load_binary(file_name: &str) -> anyhow::Result<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    {
        fetch_bytes(file_name).await
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Ok(std::fs::read(file_name)?)
    }
}

/// Fetch and decode an image into a GPU texture.
pub async fn load_texture(
    file_name: &str,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> anyhow::Result<Texture> {
    let data = load_binary(file_name).await?;
    #[cfg(feature = "assets-image")]
    {
        Texture::from_bytes(device, queue, &data, file_name)
    }
    #[cfg(not(feature = "assets-image"))]
    {
        let _ = (device, queue, data);
        anyhow::bail!(
            "decoding `{}` needs the `assets-image` feature — pass RGBA8 pixels to \
             `Texture::from_rgba8` instead",
            file_name
        )
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_bytes(url: &str) -> anyhow::Result<Vec<u8>> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("no global `window`"))?;
    let resp = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(|e| anyhow::anyhow!("fetch({url}) failed: {e:?}"))?;
    let resp: web_sys::Response = resp
        .dyn_into()
        .map_err(|_| anyhow::anyhow!("fetch({url}) did not return a Response"))?;

    if !resp.ok() {
        anyhow::bail!("fetch({url}) returned HTTP {}", resp.status());
    }

    let buffer = JsFuture::from(
        resp.array_buffer()
            .map_err(|e| anyhow::anyhow!("reading {url} as ArrayBuffer failed: {e:?}"))?,
    )
    .await
    .map_err(|e| anyhow::anyhow!("reading {url} body failed: {e:?}"))?;

    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}
