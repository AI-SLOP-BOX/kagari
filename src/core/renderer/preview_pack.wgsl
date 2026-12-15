// Preserve the CPU half-to-byte conversion, including nonfinite -> 0.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> packed: array<u32>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(source);
    if (id.x >= size.x || id.y >= size.y) { return; }
    let raw = textureLoad(source, vec2<i32>(id.xy), 0);
    let finite = (bitcast<vec4<u32>>(raw) & vec4<u32>(0x7f800000u)) != vec4<u32>(0x7f800000u);
    let rgba = select(vec4<f32>(0.0), raw, finite);
    let q = vec4<u32>(floor(clamp(rgba, vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0 + 0.5));
    packed[id.y * size.x + id.x] = q.x | (q.y << 8u) | (q.z << 16u) | (q.w << 24u);
}
