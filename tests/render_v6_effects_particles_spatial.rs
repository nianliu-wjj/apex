//! V6 tests for the opt-in effects layer: `ShaderEffect` (WGSL hot reload + CPU twin fallback),
//! `ParticleSystem` (10k particles zero steady-state reallocation), and `SpatialView` (`Camera3D`).

extern crate apex as apex_render;
use apex_render::render::{
    Camera3D, EffectFallback, ParticleEmitter, ParticleSystem, Scene3DNode, ShaderEffect,
    SpatialView, UniformBlock, UniformValue,
};

#[test]
fn shader_effect_hot_reloads_wgsl_preserves_valid_on_error_and_runs_cpu_twin()
-> Result<(), Box<dyn std::error::Error>> {
    let mut uniforms = UniformBlock::new();
    uniforms.set("tint", UniformValue::Vec4([0.2, 0.6, 1.0, 1.0]));
    uniforms.set("intensity", UniformValue::Scalar(0.8));
    assert_eq!(uniforms.to_bytes().len(), 32);

    let wgsl = "@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }";
    let mut effect = ShaderEffect::new(wgsl, uniforms, EffectFallback::Cpu)?;
    assert_eq!(effect.revision(), 1);

    // 热加载无效 WGSL 失败且保留先前可用版本。
    assert!(effect.hot_reload_wgsl("invalid { unclosed").is_err());
    assert_eq!(effect.revision(), 1);

    // 热加载有效 WGSL 推进版本。
    let rev = effect.hot_reload_wgsl(
        "@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(0.5, 0.7, 1.0, 1.0); }",
    )?;
    assert_eq!(rev, 2);

    // 软件后端 CPU 双胞胎逐像素评估有效。
    let px = effect.evaluate_cpu_twin(0.25, 0.5, 1.0);
    assert_eq!(px[3], 255);
    assert!(px[2] > px[0]);
    Ok(())
}

#[test]
fn particle_system_simulates_10k_particles_without_reallocating_and_spatial_view_sorts_depth() {
    let emitter = ParticleEmitter::new([500.0, 300.0], 0.0, 120.0, 98.0, 2.0);
    let mut ps = ParticleSystem::new(emitter, 10_000, 1337);
    let cap_before = ps.capacity();
    ps.burst(10_000);
    assert_eq!(ps.active_count(), 10_000);
    assert_eq!(ps.capacity(), cap_before);

    for _ in 0..10 {
        ps.step(1.0 / 60.0);
    }
    assert_eq!(ps.active_count(), 10_000);
    assert_eq!(ps.capacity(), cap_before);

    // 超过寿命后全部自然回收。
    for _ in 0..40 {
        ps.step(0.1);
    }
    assert_eq!(ps.active_count(), 0);

    // SpatialView 透视投影 + 远到近画师序排序。
    let cam = Camera3D::new([0.0, 0.0, 10.0], 60.0, 0.1, 100.0);
    let view = SpatialView::new(
        cam,
        vec![
            Scene3DNode::new("near", [0.0, 0.0, 5.0], 1.0),
            Scene3DNode::new("far", [1.0, 0.0, -5.0], 1.0),
            Scene3DNode::new("mid", [-1.0, 0.0, 0.0], 1.0),
            Scene3DNode::new("behind", [0.0, 0.0, 20.0], 1.0),
        ],
    );
    let projected = view.project_sorted([800.0, 600.0]);
    assert_eq!(projected.len(), 3);
    assert_eq!(projected[0].id(), "far");
    assert_eq!(projected[1].id(), "mid");
    assert_eq!(projected[2].id(), "near");
    assert!(projected[2].projected_scale() > projected[0].projected_scale());
}

#[test]
fn particle_system_clamps_actual_storage_and_handles_nonfinite_emission() {
    let emitter = ParticleEmitter::new([f32::NAN, 10.0], f32::INFINITY, f32::NAN, 0.0, 0.05);
    let mut system = ParticleSystem::new(emitter, u32::MAX, 0);
    assert!(!system.is_active());
    let cap = system.capacity();
    assert_eq!(cap, 100_000);
    system.burst(u32::MAX);
    assert_eq!(system.active_count(), cap);
    assert_eq!(system.capacity(), cap);
    assert_eq!(system.particles()[0].position(), [0.0, 10.0]);
    system.step(f32::NAN);
    assert_eq!(system.active_count(), cap);
    system.step(0.1);
    assert_eq!(system.active_count(), 0);
    assert!(!system.is_active());

    let emitter = ParticleEmitter::new([10.0; 2], 10.0, 0.0, 0.0, 0.2);
    let mut empty = ParticleSystem::new(emitter, 0, 42);
    empty.step(0.1);
    assert!(!empty.is_active());
    assert_eq!(empty.capacity(), 0);
}
