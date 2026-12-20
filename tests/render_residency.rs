//! GPU texture residency byte-budget LRU eviction and frame-fence deferred deletion tests.

extern crate apex as apex_base;
extern crate apex as apex_render;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use apex_base::core::PhysicalSize;
use apex_base::scene::{Bitmap, BitmapFormat};
use apex_render::render::ResidencyCache;

struct TrackedResource {
    dropped: Arc<AtomicUsize>,
}

impl Drop for TrackedResource {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::Relaxed);
    }
}

fn solid_bitmap(
    seed: u8,
    width: u32,
    height: u32,
) -> Result<Bitmap, apex_base::scene::BitmapError> {
    let len = (width * height * 4) as usize;
    Bitmap::new(
        PhysicalSize::new(width, height),
        BitmapFormat::Rgba8Srgb,
        vec![seed; len],
    )
}

#[test]
fn residency_cache_enforces_byte_budget_and_defers_drop_until_frame_fence()
-> Result<(), Box<dyn std::error::Error>> {
    // 每张 4x4 RGBA8 位图占 64 字节；设置预算 128 字节（最多驻留 2 张）。
    let mut cache: ResidencyCache<TrackedResource> = ResidencyCache::new(128);
    let dropped = Arc::new(AtomicUsize::new(0));

    let a = solid_bitmap(1, 4, 4)?;
    let b = solid_bitmap(2, 4, 4)?;
    let c = solid_bitmap(3, 4, 4)?;

    // 第 1 帧使用 A 和 B（总计 128B，刚好满足预算）。
    cache.begin_frame(1);
    let (hit_a, up_a) = cache.ensure(&a, 1, || {
        Ok(TrackedResource {
            dropped: Arc::clone(&dropped),
        })
    })?;
    let (hit_b, up_b) = cache.ensure(&b, 1, || {
        Ok(TrackedResource {
            dropped: Arc::clone(&dropped),
        })
    })?;
    assert!(!hit_a && up_a == 64);
    assert!(!hit_b && up_b == 64);
    cache.end_frame(1);
    assert_eq!(*cache.stats().resident_bytes(), 128);
    assert_eq!(*cache.stats().evictions(), 0);

    // 第 2 帧命中 B 并引入 C（A 未在本帧使用，超出 128B 预算 -> LRU 驱逐 A 到延迟删除队列）。
    cache.begin_frame(2);
    let (hit_b2, up_b2) = cache.ensure(&b, 2, || {
        Ok(TrackedResource {
            dropped: Arc::clone(&dropped),
        })
    })?;
    let (hit_c, up_c) = cache.ensure(&c, 2, || {
        Ok(TrackedResource {
            dropped: Arc::clone(&dropped),
        })
    })?;
    assert!(hit_b2 && up_b2 == 0);
    assert!(!hit_c && up_c == 64);
    cache.end_frame(2);

    // A 已被驱逐出活跃表，但在第 1 帧围栏完成前不能立即释放 GPU 资源！
    assert_eq!(*cache.stats().resident_bytes(), 128);
    assert_eq!(*cache.stats().evictions(), 1);
    assert_eq!(*cache.stats().deferred_count(), 1);
    assert_eq!(dropped.load(Ordering::Relaxed), 0);

    // 围栏尚未推进到第 1 帧 -> 仍然保持延迟。
    cache.retire_completed(0);
    assert_eq!(dropped.load(Ordering::Relaxed), 0);

    // GPU 完成第 1 帧后安全释放 A。
    cache.retire_completed(1);
    assert_eq!(dropped.load(Ordering::Relaxed), 1);
    assert_eq!(*cache.stats().deferred_count(), 0);
    Ok(())
}

#[test]
fn gpu_recovery_state_machine_and_surface_options_work() {
    use apex_render::render::{
        GpuRecoveryMachine, GpuRecoveryState, SurfaceAlphaMode, SurfaceOptions,
    };

    let mut machine = GpuRecoveryMachine::new();
    assert_eq!(machine.state(), GpuRecoveryState::Active);
    machine.on_device_lost();
    assert_eq!(machine.state(), GpuRecoveryState::Lost);
    machine.begin_recovery();
    assert_eq!(machine.state(), GpuRecoveryState::Recovering);
    machine.on_recovery_failed();
    assert_eq!(machine.state(), GpuRecoveryState::SoftwareFallback);
    assert_eq!(machine.recovery_attempts(), 1);
    machine.on_retry_success();
    assert_eq!(machine.state(), GpuRecoveryState::Active);

    let opts = SurfaceOptions::default()
        .with_alpha(SurfaceAlphaMode::Premultiplied)
        .with_vsync(false);
    assert_eq!(opts.alpha(), SurfaceAlphaMode::Premultiplied);
    assert!(!opts.vsync());
}

#[test]
fn failed_upload_is_not_cached_and_active_texture_survives_a_zero_budget()
-> Result<(), Box<dyn std::error::Error>> {
    use apex_render::render::GpuError;

    let mut cache = ResidencyCache::new(0);
    let bitmap = solid_bitmap(1, 2, 2)?;
    let before = cache.stats();
    cache.begin_frame(1);
    assert!(matches!(
        cache.ensure(&bitmap, 1, || Err(GpuError::UnsupportedFormat)),
        Err(GpuError::UnsupportedFormat)
    ));
    assert_eq!(cache.stats(), before);
    assert_eq!(cache.ensure(&bitmap, 1, || Ok(42))?, (false, 16));
    cache.end_frame(1);
    assert_eq!(cache.get(&bitmap), Some(&42));
    assert_eq!(
        cache.ensure(&bitmap, 1, || Err(GpuError::UnsupportedFormat))?,
        (true, 0)
    );
    cache.begin_frame(2);
    cache.end_frame(2);
    assert_eq!(*cache.stats().deferred_count(), 1);
    cache.clear();
    assert_eq!(*cache.stats().deferred_count(), 0);
    assert_eq!(*cache.stats().resident_bytes(), 0);
    assert_eq!(*cache.stats().hits(), 1);
    Ok(())
}
