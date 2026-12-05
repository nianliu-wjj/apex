struct Viewport {
    size: vec2f,
    scale: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> viewport: Viewport;
@group(1) @binding(0) var bitmap: texture_2d_array<f32>;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) bounds: vec4f,
    @location(1) @interpolate(flat) clip: vec4f,
    @location(2) @interpolate(flat) top: vec4f,
    @location(3) @interpolate(flat) bottom: vec4f,
    @location(4) @interpolate(flat) shape: vec4f,
};

@vertex
fn vs(
    @builtin(vertex_index) index: u32,
    @location(0) bounds: vec4f,
    @location(1) clip: vec4f,
    @location(2) top: vec4f,
    @location(3) bottom: vec4f,
    @location(4) shape: vec4f,
) -> Vertex {
    let corners = array(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1),
                        vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));
    let pad = vec2f(0.5 / viewport.scale + shape.y);
    let extent = viewport.size / viewport.scale;
    let low = clamp(max(bounds.xy - pad, clip.xy), vec2f(0), extent);
    let high = clamp(min(bounds.zw + pad, clip.zw), low, extent);
    let logical = mix(low, high, corners[index]);
    let ndc = logical * viewport.scale / viewport.size * vec2f(2, -2) + vec2f(-1, 1);
    return Vertex(vec4f(ndc, 0, 1), bounds, clip, top, bottom, shape);
}

@fragment
fn fs(v: Vertex) -> @location(0) vec4f {
    let point = v.position.xy / viewport.scale;
    if any(point < v.clip.xy) || any(point >= v.clip.zw) {
        discard;
    }
    let size = v.bounds.zw - v.bounds.xy;
    if v.shape.z != 0.0 {
        if any(point < v.bounds.xy) || any(point >= v.bounds.zw) {
            discard;
        }
        let offset = (point - v.bounds.xy) / size * (v.bottom.zw - v.bottom.xy);
        let texel = vec2i(clamp(v.bottom.xy + floor(offset), v.bottom.xy, v.bottom.zw - 1.0));
        let sample = textureLoad(bitmap, texel, i32(v.shape.w), 0);
        if v.shape.z == 2.0 {
            return v.top * sample.r;
        }
        return v.top * vec4f(sample.rgb * sample.a, sample.a);
    }
    let half = size * 0.5;
    let radius = v.shape.x;
    let feather = v.shape.y;
    let q = abs((point - v.bounds.xy) - half) - half + radius;
    let d = length(max(q, vec2f(0))) + min(max(q.x, q.y), 0) - radius;
    let aa = 0.5 / viewport.scale;
    let coverage = clamp((aa + feather - d) / (2 * aa + feather), 0, 1);
    let u = clamp((point.y - v.bounds.y) / size.y, 0, 1);
    return mix(v.top, v.bottom, u) * coverage;
}
