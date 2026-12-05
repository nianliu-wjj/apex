use super::*;

#[test]
fn frame_stats_count_gpu_and_software_frames_and_preserve_stage_timings() {
    let ms = Duration::from_millis;
    let mut stats = FrameStats::default();
    assert_eq!(stats.last_gpu_frame(), None);
    let view = ViewSyncTiming {
        build: ms(1),
        reconcile: ms(2),
        layout: ms(3),
        paint: ms(4),
    };
    assert_eq!(view.total(), ms(10));
    assert_eq!(
        (
            *view.build(),
            *view.reconcile(),
            *view.layout(),
            *view.paint()
        ),
        (ms(1), ms(2), ms(3), ms(4))
    );
    stats.set_view_sync(view);
    stats.set_render_stages(ms(5), ms(6), ms(7));
    assert_eq!(stats.view_sync(), view);
    assert_eq!(
        (stats.paint_list(), stats.prepare(), stats.present()),
        (ms(5), ms(6), ms(7))
    );
    let gpu = GpuFrame::with_all(2, 100, 200);
    stats.record(Some(gpu), ms(20), ms(15));
    assert_eq!(
        (
            stats.frames(),
            stats.gpu_submissions(),
            stats.last_gpu_frame()
        ),
        (1, 1, Some(gpu))
    );
    assert_eq!(
        (stats.last_frame_time(), stats.last_render_time()),
        (ms(20), ms(15))
    );
    stats.record(None, ms(10), ms(10));
    assert_eq!(
        (
            stats.frames(),
            stats.gpu_submissions(),
            stats.last_gpu_frame()
        ),
        (2, 1, None)
    );
    stats.frames = u64::MAX;
    stats.gpu_submissions = u64::MAX;
    stats.record(Some(gpu), ms(1), ms(1));
    assert_eq!(
        (stats.frames(), stats.gpu_submissions()),
        (u64::MAX, u64::MAX)
    );
}
