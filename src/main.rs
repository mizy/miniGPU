//! `cargo run` has nothing to show on its own: `mini_gpu` is a library, and the
//! interesting entry points are the Storybook and the examples.
//!
//! This stub exists so the crate root still builds as a binary; it just points
//! at the real entry points.

fn main() {
    println!(
        "\
mini_gpu — a web-first WebGPU rendering engine.

This is a library, not an application. Try:

  the demo (a Storybook, needs wasm-pack)
    make storybook               # build the wasm package, then serve the demo
                                 #   -> http://127.0.0.1:6006
    make probe                   # verify every story in headless Chrome

  the library package
    make wasm                    # minimal -> dist/pkg
    make wasm-loaders            # with .obj/.glb parsing (larger)

  desktop examples (the headless/batch reference)
    make triangle                # a hand-written WGSL shader
    make blinn                   # Blinn-Phong shading
    make instance                # 100 quads, one draw call
    make gltf / make objloader   # model loading
    make compute                 # raw wgpu compute

  checks
    make check                   # library, examples and wasm crate
    make test

Run `make help` for the full list."
    );
}
