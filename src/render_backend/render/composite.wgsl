struct CompositeUniforms {
    texel_step: vec2f,
    radius: f32,
    opacity: f32,
    blend_mode: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var<uniform> params: CompositeUniforms;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var dst_tex: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;

struct FsIn {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) idx: u32) -> FsIn {
    let verts = array(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
    let p = verts[idx];
    let uv = vec2f(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return FsIn(vec4f(p, 0.0, 1.0), uv);
}

// Dual-Kawase 9-tap 背景模糊着色器（用于半分辨率 backdrop_blur 离屏通道）。
@fragment
fn fs_blur(in: FsIn) -> @location(0) vec4f {
    let step = params.texel_step * max(params.radius * 0.5, 0.5);
    var acc = textureSample(src_tex, linear_sampler, in.uv) * 4.0;
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(step.x, step.y));
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(-step.x, step.y));
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(step.x, -step.y));
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(-step.x, -step.y));
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(step.x * 2.0, 0.0)) * 0.5;
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(-step.x * 2.0, 0.0)) * 0.5;
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(0.0, step.y * 2.0)) * 0.5;
    acc += textureSample(src_tex, linear_sampler, in.uv + vec2f(0.0, -step.y * 2.0)) * 0.5;
    return acc / 10.0;
}

fn lum(c: vec3f) -> f32 {
    return 0.3 * c.r + 0.59 * c.g + 0.11 * c.b;
}

fn clip_color(c_in: vec3f) -> vec3f {
    let l = lum(c_in);
    let n = min(c_in.r, min(c_in.g, c_in.b));
    let x = max(c_in.r, max(c_in.g, c_in.b));
    var c = c_in;
    if n < 0.0 {
        c = vec3f(l) + (c - vec3f(l)) * (l / max(l - n, 1e-5));
    }
    if x > 1.0 {
        c = vec3f(l) + (c - vec3f(l)) * ((1.0 - l) / max(x - l, 1e-5));
    }
    return clamp(c, vec3f(0.0), vec3f(1.0));
}

fn set_lum(c: vec3f, l: f32) -> vec3f {
    let d = l - lum(c);
    return clip_color(c + vec3f(d));
}

fn sat(c: vec3f) -> f32 {
    return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
}

fn set_sat(c_in: vec3f, s: f32) -> vec3f {
    let mn = min(c_in.r, min(c_in.g, c_in.b));
    let mx = max(c_in.r, max(c_in.g, c_in.b));
    if mx <= mn + 1e-5 {
        return vec3f(0.0);
    }
    return (c_in - vec3f(mn)) * (s / (mx - mn));
}

fn blend_channel(d: f32, s: f32, mode: u32) -> f32 {
    switch mode {
        case 1u: { return d * s; }
        case 2u: { return 1.0 - (1.0 - d) * (1.0 - s); }
        case 3u: { return select(1.0 - 2.0 * (1.0 - d) * (1.0 - s), 2.0 * d * s, d < 0.5); }
        case 4u: { return min(d, s); }
        case 5u: { return max(d, s); }
        case 6u: { return select(min(1.0, d / max(1.0 - s, 1e-5)), 1.0, s >= 1.0); }
        case 7u: { return select(1.0 - min(1.0, (1.0 - d) / max(s, 1e-5)), 0.0, s <= 0.0); }
        case 8u: { return select(1.0 - 2.0 * (1.0 - d) * (1.0 - s), 2.0 * d * s, s < 0.5); }
        case 9u: { return (1.0 - 2.0 * s) * d * d + 2.0 * s * d; }
        case 10u: { return abs(d - s); }
        case 11u: { return d + s - 2.0 * d * s; }
        default: { return s; }
    }
}

fn blend_rgb(d: vec3f, s: vec3f, mode: u32) -> vec3f {
    if mode == 12u { return set_lum(set_sat(s, sat(d)), lum(d)); }
    if mode == 13u { return set_lum(set_sat(d, sat(s)), lum(d)); }
    if mode == 14u { return set_lum(s, lum(d)); }
    if mode == 15u { return set_lum(d, lum(s)); }
    return vec3f(
        blend_channel(d.r, s.r, mode),
        blend_channel(d.g, s.g, mode),
        blend_channel(d.b, s.b, mode),
    );
}

// 完整 16 种 W3C 混合模式与组透明度离屏合成着色器。
@fragment
fn fs_composite(in: FsIn) -> @location(0) vec4f {
    let src_premul = textureSample(src_tex, linear_sampler, in.uv);
    let dst_premul = textureSample(dst_tex, linear_sampler, in.uv);
    let sa = clamp(src_premul.a * params.opacity, 0.0, 1.0);
    if sa <= 1e-5 {
        return dst_premul;
    }
    let s = select(vec3f(0.0), src_premul.rgb / max(src_premul.a, 1e-5), src_premul.a > 1e-5);
    let d = select(vec3f(0.0), dst_premul.rgb / max(dst_premul.a, 1e-5), dst_premul.a > 1e-5);
    let blended = blend_rgb(d, s, params.blend_mode);
    let out_rgb = d * (1.0 - sa) + blended * sa;
    let out_a = sa + dst_premul.a * (1.0 - sa);
    return vec4f(out_rgb * out_a, out_a);
}
