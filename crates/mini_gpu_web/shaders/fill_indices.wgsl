// A standalone compute dispatch — no engine, no scene, just a `wgpu::Device`.
//
// Writes the invocation index into a storage buffer, which is enough to prove
// the dispatch actually ran: an unrun (or partially run) dispatch leaves zeros
// behind, and a wrong workgroup count leaves a tail of zeros.

struct Data {
    values: array<u32, 1024>,
};

@group(0) @binding(0) var<storage, read_write> data: Data;

@compute
@workgroup_size(8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    data.values[id.x] = id.x;
}
