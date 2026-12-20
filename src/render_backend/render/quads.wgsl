struct Viewport {
    size: vec2f,
    scale: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> viewport: Viewport;
@group(1) @binding(0) var bitmap: texture_2d_array<f32>;

struct GradientStop {
    color: vec4f,
    offset: f32,
};
@group(0) @binding(1) var<storage, read> gradient_stops: array<GradientStop>;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) bounds: vec4f,
    @location(1) @interpolate(flat) clip: vec4f,
    @location(2) @interpolate(flat) top: vec4f,
    @location(3) @interpolate(flat) bottom: vec4f,
    @location(4) @interpolate(flat) shape: vec4f,
};

fn corner_radius(p: vec2f, c: vec4f) -> f32 {
    let r_top = select(c.x, c.y, p.x > 0.0);
    let r_bot = select(c.w, c.z, p.x > 0.0);
    return select(r_top, r_bot, p.y > 0.0);
}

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
    let extra = select(shape.y, 0.0, shape.z == 4.0);
    let pad = vec2f(0.5 / viewport.scale + extra);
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
    let mode = v.shape.z;
    if mode == 1.0 || mode == 2.0 {
        if any(point < v.bounds.xy) || any(point >= v.bounds.zw) {
            discard;
        }
        // Keep pixel centers physical until the final source ratio, preserving texel boundaries.
        let offset = (v.position.xy - v.bounds.xy * viewport.scale)
            * ((v.bottom.zw - v.bottom.xy) / (size * viewport.scale));
        let texel = vec2i(clamp(v.bottom.xy + floor(offset), v.bottom.xy, v.bottom.zw - 1.0));
        let sample = textureLoad(bitmap, texel, i32(v.shape.w), 0);
        if mode == 2.0 {
            return v.top * sample.r;
        }
        return v.top * vec4f(sample.rgb * sample.a, sample.a);
    }
    let half = size * 0.5;
    let aa = 0.5 / viewport.scale;
    if mode == 3.0 {
        // 解析外阴影：支持四角独立圆角 (v.bottom = [tl, tr, br, bl]) 与对称 smoothstep(-blur, blur, d)。
        let p = (point - v.bounds.xy) - half;
        let r = corner_radius(p, v.bottom);
        let q = abs(p) - half + r;
        let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
        let blur = max(v.shape.y, aa);
        let alpha = 1.0 - smoothstep(-blur, blur, d);
        return v.top * alpha;
    }
    if mode == 4.0 {
        // 解析内阴影（inset）：裁剪在盒内并从边界向内平滑衰减。
        let p = (point - v.bounds.xy) - half;
        let r = corner_radius(p, v.bottom);
        let q = abs(p) - half + r;
        let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
        let inside = clamp((aa - d) / (2.0 * aa), 0.0, 1.0);
        let blur = max(v.shape.y, aa);
        let spread = v.shape.x;
        let inner = smoothstep(-blur, 0.0, d + spread);
        return v.top * (inside * inner);
    }
    let radius = v.shape.x;
    let feather = v.shape.y;
    let from_edge = abs((point - v.bounds.xy) - half) - half;
    let q = from_edge + radius;
    let d = length(max(q, vec2f(0))) + min(max(q.x, q.y), 0) - radius;
    var coverage = clamp((aa + feather - d) / (2 * aa + feather), 0, 1);
    let stroke = v.shape.w;
    if stroke > 0.0 && stroke < min(half.x, half.y) {
        var inner_dist = d + stroke;
        if stroke > radius {
            let inner = from_edge + stroke;
            inner_dist = length(max(inner, vec2f(0))) + min(max(inner.x, inner.y), 0);
        }
        coverage = max(coverage - clamp((aa - inner_dist) / (2 * aa), 0, 1), 0.0);
    }
    if mode == 6.0 {
        let u = 0.5 + dot((point - v.bounds.xy) - half, v.top.xy);
        return srgb_to_linear(gradient_at(u, u32(v.top.z), u32(v.top.w))) * (coverage * v.bottom.x);
    }
    let u = clamp((point.y - v.bounds.y) / size.y, 0, 1);
    let color = mix(v.top, v.bottom, u);
    if mode == 5.0 {
        return srgb_to_linear(color) * coverage;
    }
    return color * coverage;
}

fn srgb_to_linear(color: vec4f) -> vec4f {
    if color.a <= 0.0 {
        return color;
    }
    let srgb = color.rgb / color.a;
    let linear = select(srgb / 12.92, pow((srgb + 0.055) / 1.055, vec3f(2.4)), srgb > vec3f(0.04045));
    return vec4f(linear * color.a, color.a);
}

fn gradient_at(u: f32, first: u32, end: u32) -> vec4f {
    var lo = first;
    var hi = end;
    while lo < hi {
        let mid = (lo + hi) / 2u;
        if gradient_stops[mid].offset <= u {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if lo == first {
        return gradient_stops[first].color;
    }
    let prev = gradient_stops[lo - 1u];
    if lo == end {
        return prev.color;
    }
    let next = gradient_stops[lo];
    return mix(prev.color, next.color, (u - prev.offset) / (next.offset - prev.offset));
}
