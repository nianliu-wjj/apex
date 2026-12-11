use super::*;

#[test]
fn benchmark_waits_for_warmup_finishes_once_and_rejects_slow_cadence() {
    let finished = Rc::new(Cell::new(None));
    let mut sample = DesktopBenchmark::new(BenchmarkScenario::Stress, Rc::clone(&finished));
    let diagnostics = FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
    let now = Instant::now();
    sample.scrolled = true;
    sample.record(Backend::Software, FrameStats::default(), now, &diagnostics);
    assert_eq!(sample.frames, 0);
    assert!(!sample.scrolled);
    assert_eq!(finished.get(), None);
    sample.scrolled = true;
    sample.record(
        Backend::Software,
        FrameStats::default(),
        now + Duration::from_secs(2),
        &diagnostics,
    );
    assert_eq!(sample.frames, 1);
    assert_eq!(sample.scrolled_frames, 1);
    assert_eq!(sample.frame_cadence.sample_count(), 0);
    sample.record(
        Backend::Software,
        FrameStats::default(),
        now + Duration::from_secs(62),
        &diagnostics,
    );
    assert_eq!(sample.frames, 2);
    assert_eq!(sample.frame_cadence.sample_count(), 1);
    assert_eq!(finished.get(), Some(false));
    sample.record(
        Backend::Software,
        FrameStats::default(),
        now + Duration::from_secs(63),
        &diagnostics,
    );
    assert_eq!(sample.frames, 2);
    assert_eq!(finished.get(), Some(false));
}

#[test]
fn benchmark_disables_user_input_and_closes_only_after_sampling_finishes() {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz60,
        false,
    );
    let mut observer = WorkbenchObserver::new(state, false);
    assert!(observer.accepts_input());
    assert!(!observer.should_close());
    let finished = Rc::new(Cell::new(None));
    observer.benchmark = Some(DesktopBenchmark::new(
        BenchmarkScenario::Table,
        Rc::clone(&finished),
    ));
    assert!(!observer.accepts_input());
    assert!(!observer.should_close());
    let now = Instant::now();
    observer.on_presented(Backend::Software, FrameStats::default(), now);
    observer.on_presented(
        Backend::Software,
        FrameStats::default(),
        now + Duration::from_secs(62),
    );
    assert_eq!(finished.get(), Some(false));
    assert!(observer.should_close());
}

#[test]
fn table_benchmark_budget_requires_ninety_five_percent_scrolling() {
    let mut sample = DesktopBenchmark::new(BenchmarkScenario::Table, Rc::default());
    sample.frames = 100;
    sample.gpu_frames = 100;
    sample.scrolled_frames = 95;
    sample.sync.record(1.0);
    sample.render.record(1.0);
    sample.frame_cadence.record(16.0);
    assert!(sample.budget_met(59.94, 60, Backend::Gpu));
    assert!(!sample.budget_met(59.0, 60, Backend::Gpu));
    sample.scrolled_frames = 94;
    assert!(!sample.budget_met(60.0, 60, Backend::Gpu));
}

#[test]
fn native_budget_checks_each_refresh_tier_cadence_and_actual_backend() {
    for rate in [120, 144, 165, 180, 240] {
        let mut sample = DesktopBenchmark::new(BenchmarkScenario::Stress, Rc::default());
        sample.frames = 2;
        sample.sync.record(1.0);
        sample.render.record(1.0);
        let fps = 0.9 * f64::from(rate);
        assert!(!sample.budget_met(fps, rate, Backend::Software));
        sample.frame_cadence.record(1000.0 / f64::from(rate));
        assert!(sample.budget_met(fps, rate, Backend::Software));
        assert!(!sample.budget_met(fps - 0.01, rate, Backend::Software));
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            assert!(!sample.budget_met(invalid, rate, Backend::Software));
        }
        assert!(!sample.budget_met(fps, 0, Backend::Software));
        assert!(!sample.budget_met(fps, rate, Backend::Auto));
        assert!(!sample.budget_met(fps, rate, Backend::Gpu));
        sample.gpu_frames = sample.frames;
        assert!(sample.budget_met(fps, rate, Backend::Gpu));
        assert!(!sample.budget_met(fps, rate, Backend::Software));
        sample.frame_cadence.record(1000.0 / f64::from(rate) + 0.01);
        assert!(!sample.budget_met(fps, rate, Backend::Gpu));
    }
}

#[test]
fn native_budget_rejects_consecutive_late_intervals_even_with_passing_p95() {
    for consecutive in [false, true] {
        let mut sample = DesktopBenchmark::new(BenchmarkScenario::Stress, Rc::default());
        let diagnostics =
            FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz120, false);
        let start = Instant::now();
        sample.warmup_started = Some(start);
        let mut now = start + Duration::from_secs(2);
        sample.record(Backend::Software, FrameStats::default(), now, &diagnostics);
        for index in 0..100 {
            let late = index == 30 || index == if consecutive { 31 } else { 40 };
            now += Duration::from_millis(if late { 9 } else { 8 });
            sample.record(Backend::Software, FrameStats::default(), now, &diagnostics);
        }
        assert_eq!(sample.frame_cadence.p95_ms(), 8.0);
        assert_eq!(
            sample.budget_met(120.0, 120, Backend::Software),
            !consecutive
        );
    }
}

#[test]
fn animation_pauses_outside_stress_tab_and_clamps_a_delayed_frame() {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        false,
    );
    let mut observer = WorkbenchObserver::new(state.clone(), false);
    let now = Instant::now();
    assert!(observer.on_frame(now));
    let phase = state.animation_phase();
    assert!(phase > 0.0);
    observer.on_frame(now + Duration::from_secs(10));
    let advanced = state.animation_phase() - phase;
    assert!((advanced - 0.24).abs() < 1e-5);
    state.toggle_animation_running();
    let paused = state.animation_phase();
    observer.on_frame(now + Duration::from_secs(20));
    assert_eq!(state.animation_phase(), paused);
    state.toggle_animation_running();
    state.set_active_tab(WorkbenchTab::ComponentLab);
    observer.on_frame(now + Duration::from_secs(30));
    assert_eq!(state.animation_phase(), paused);
}
