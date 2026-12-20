//! Tests for ShaderToy multi-pass graphs, cross-frame path tessellation caching, and partial
//! texture delta upload planning.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize, Rgba};
use apex_base::scene::{Bitmap, BitmapFormat, PathPrim};
use apex_render::render::{
    ChannelSource, PathGeometryCache, ShaderPassSpec, ShaderToyError, ShaderToyGraph, TextureDelta,
};

#[test]
fn shadertoy_graph_validates_passes_channels_uniforms_and_hot_reloads()
-> Result<(), Box<dyn std::error::Error>> {
    let mut graph = ShaderToyGraph::new();
    let pass0 = ShaderPassSpec::new(
        "feedback",
        "@fragment fn fs() -> @location(0) vec4<f32> { return vec4(1.0); }",
    )
    .with_channel(0, ChannelSource::SelfFeedback);
    let idx0 = graph.add_pass(pass0)?;
    assert_eq!(idx0, 0);

    let pass1 = ShaderPassSpec::new(
        "composite",
        "@fragment fn fs() -> @location(0) vec4<f32> { return vec4(0.5); }",
    )
    .with_channel(0, ChannelSource::Pass(idx0))
    .with_channel(1, ChannelSource::Image(42));
    let idx1 = graph.add_pass(pass1)?;
    assert_eq!(idx1, 1);

    // 设置 16 个合法自定义 uniform，第 17 个应返回 UniformLimitExceeded。
    for i in 0..16 {
        graph.set_uniform(&format!("u_{i}"), [i as f32, 0.0, 0.0, 1.0])?;
    }
    assert_eq!(
        graph.set_uniform("u_overflow", [0.0; 4]),
        Err(ShaderToyError::UniformLimitExceeded { max: 16 })
    );

    // 越界 pass 引用被显式拒绝。
    let bad = ShaderPassSpec::new("bad", "fn fs() {}").with_channel(0, ChannelSource::Pass(99));
    assert_eq!(
        graph.add_pass(bad),
        Err(ShaderToyError::InvalidPassChannel {
            pass_index: 2,
            channel: 0,
            target: 99,
        })
    );

    graph.validate()?;
    let rev_before = graph.revision();
    graph.reload_pass_source(
        idx0,
        "@fragment fn fs() -> @location(0) vec4<f32> { return vec4(0.25); }",
    )?;
    assert!(graph.revision() > rev_before);

    // 确定性软件回退求值返回匹配目标尺寸的 RGBA 像素并支持 SelfFeedback 帧状态推进。
    let frame1 = graph.evaluate_software(PhysicalSize::new(8, 8), 0.016)?;
    let frame2 = graph.evaluate_software(PhysicalSize::new(8, 8), 0.032)?;
    assert_eq!(frame1.len(), 8 * 8 * 4);
    assert_eq!(frame2.len(), 8 * 8 * 4);
    Ok(())
}

#[test]
fn path_geometry_cache_eliminates_repeat_triangulation_across_frames()
-> Result<(), Box<dyn std::error::Error>> {
    let poly = PathPrim::new(
        vec![
            [0.0, 0.0],
            [50.0, 0.0],
            [50.0, 50.0],
            [25.0, 20.0],
            [0.0, 50.0],
        ],
        Rgba::from(Color::rgb(64, 128, 255)),
    )
    .ok_or("poly")?;

    let mut cache = PathGeometryCache::new(64);
    let mut first_len = 0usize;
    for frame in 0..60 {
        let mesh = cache.get_or_tessellate(&poly, 1.0);
        if frame == 0 {
            first_len = mesh.fill_triangles().len();
            assert!(first_len > 0);
        } else {
            assert_eq!(mesh.fill_triangles().len(), first_len);
        }
    }
    assert_eq!(cache.misses(), 1);
    assert_eq!(cache.hits(), 59);
    Ok(())
}

#[test]
fn texture_delta_extracts_exact_subrect_bytes_and_rejects_out_of_bounds()
-> Result<(), Box<dyn std::error::Error>> {
    let bytes: Vec<u8> = (0u8..64).collect();
    let bitmap = Bitmap::new(PhysicalSize::new(8, 8), BitmapFormat::Mask8, bytes)?;
    let delta = TextureDelta::from_bitmap(&bitmap, [2, 3], [4, 2]).ok_or("valid subrect")?;
    assert_eq!(delta.origin(), [2, 3]);
    assert_eq!(delta.extent(), [4, 2]);
    assert_eq!(delta.bytes_per_row(), 4);
    assert_eq!(delta.data(), &[26, 27, 28, 29, 34, 35, 36, 37]);
    assert!(TextureDelta::from_bitmap(&bitmap, [6, 6], [4, 4]).is_none());
    Ok(())
}
