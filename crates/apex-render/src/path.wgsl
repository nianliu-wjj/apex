struct Viewport {
    size: vec2f,
    scale: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> viewport: Viewport;

struct PathVertex {
    @location(0) pos: vec2f,
    @location(1) color: vec4f,
    @location(2) clip: vec4f,
};

struct VsOut {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) @interpolate(flat) clip: vec4f,
};

@vertex
fn vs(v: PathVertex) -> VsOut {
    let ndc = v.pos * viewport.scale / viewport.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    return VsOut(vec4f(ndc, 0.0, 1.0), v.color, v.clip);
}

@fragment
fn fs(v: VsOut) -> @location(0) vec4f {
    let point = v.position.xy / viewport.scale;
    if any(point < v.clip.xy) || any(point >= v.clip.zw) {
        discard;
    }
    return v.color;
}
