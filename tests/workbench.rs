//! End-to-end integration tests for the Apex Workbench showcase and real-time FPS monitor demo.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex::runtime::{Backend, FrameStats, HeadlessWindow, ViewHost, ViewObserver};
use apex_workbench::app::{
    AppConfig, WINDOW_HEIGHT, WINDOW_WIDTH, WorkbenchObserver, build_view_host, parse_args,
    run_headless_smoke,
};
use apex_workbench::state::{MAX_STRESS_NODES, WorkbenchState, WorkbenchTab};
use apex_workbench::telemetry::{
    FpsTracker, FrameBudgetHealth, HISTORY_CAPACITY, IDLE_DECAY_DELAY, ON_DEMAND_HUD_DEBOUNCE,
    SamplingMode, TargetRefreshRate,
};

#[test]
fn cli_argument_parsing_supports_all_modes_and_rejects_invalid_flags() -> anyhow::Result<()> {
    let default_cfg = parse_args(std::iter::empty::<&str>())?;
    assert_eq!(default_cfg, AppConfig::default());
    assert_eq!(default_cfg.backend(), Backend::Auto);
    assert_eq!(default_cfg.initial_mode(), SamplingMode::Continuous);
    assert_eq!(default_cfg.target_rate(), TargetRefreshRate::Hz120);
    assert!(default_cfg.vsync());

    let custom = parse_args([
        "--headless",
        "--software",
        "--no-vsync",
        "--idle",
        "--target-fps",
        "180",
    ])?;
    assert!(custom.headless());
    assert_eq!(custom.backend(), Backend::Software);
    assert!(!custom.vsync());
    assert_eq!(custom.initial_mode(), SamplingMode::OnDemandIdle);
    assert_eq!(custom.target_rate(), TargetRefreshRate::Hz180);

    assert_eq!(parse_args(["--gpu"])?.backend(), Backend::Gpu);
    assert!(parse_args(["--help"])?.show_help());
    assert!(parse_args(["-h"])?.show_help());

    assert!(parse_args(["--benchmark", "--gpu", "--no-vsync"]).is_ok());
    assert!(parse_args(["--benchmark", "--headless"]).is_err());
    assert!(parse_args(["--benchmark", "--idle"]).is_err());
    assert!(parse_args(["--invalid-flag"]).is_err());
    assert!(parse_args(["--target-fps"]).is_err());
    assert!(parse_args(["--target-fps", "fast"]).is_err());
    assert!(parse_args(["--target-fps", "90"]).is_err());
    Ok(())
}

#[test]
fn headless_workbench_renders_all_tabs_themes_and_collapsible_fps_bar() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz144,
        true,
    );

    // 预填充 45 帧合成采样，验证底部 40 帧柱状趋势图满槽渲染与健康度着色。
    let mut tracker = FpsTracker::new(SamplingMode::Continuous, TargetRefreshRate::Hz144, true);
    let base = Instant::now();
    for idx in 0..45_u64 {
        let render_ms = match idx % 3 {
            0 => 2.1,
            1 => 8.5,
            _ => 12.4,
        };
        tracker.record_frame(
            Backend::Gpu,
            render_ms,
            idx + 1,
            idx + 1,
            Some(22),
            base + Duration::from_millis(idx * 7),
        );
    }
    let snap = tracker.snapshot();
    assert_eq!(snap.history().len(), HISTORY_CAPACITY);
    assert!(snap.live_fps() > 100.0);
    assert_eq!(snap.health(), FrameBudgetHealth::OverBudget);
    state.set_telemetry(snap);

    let mut host = build_view_host(graph, state.clone());
    let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
    let mut window = HeadlessWindow::new(size, Color::rgb(15, 20, 28));

    assert_eq!(state.active_tab(), WorkbenchTab::StressLab);
    assert!(state.is_dark_theme());
    assert!(state.is_fps_expanded());
    assert_workbench_frame(&mut window, &mut host, size, "初次挂载性能压测场")?;

    // 场景未变化时不应增加实际绘制帧数。
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(!window.render()?);
    assert_eq!(window.stats().frames(), 1);

    state.set_stress_node_count(MAX_STRESS_NODES);
    assert_eq!(state.stress_node_count(), MAX_STRESS_NODES);
    assert_workbench_frame(&mut window, &mut host, size, "增加压测节点")?;

    state.toggle_fps_expanded();
    assert!(!state.is_fps_expanded());
    assert_workbench_frame(&mut window, &mut host, size, "折叠帧率监控栏")?;

    state.set_active_tab(WorkbenchTab::ComponentLab);
    for invalid in ["", "dev.apex.dev", "dev@apex"] {
        state.set_email_input(String::from(invalid));
        state.submit_email();
        assert!(!state.email_feedback().0, "误接受无效邮箱：{invalid:?}");
    }
    assert_workbench_frame(&mut window, &mut host, size, "显示邮箱校验失败")?;
    state.set_email_input(String::from("workbench@apex.dev"));
    state.submit_email();
    assert!(state.email_feedback().0);
    assert_workbench_frame(&mut window, &mut host, size, "显示邮箱校验通过")?;

    state.toggle_theme();
    assert!(!state.is_dark_theme());
    assert_workbench_frame(&mut window, &mut host, size, "切换浅色主题")?;

    state.toggle_density();
    state.set_active_tab(WorkbenchTab::VirtualTable);
    assert_workbench_frame(&mut window, &mut host, size, "切换到十万行虚拟表")?;

    state.toggle_fps_expanded();
    assert!(state.is_fps_expanded());
    assert_workbench_frame(&mut window, &mut host, size, "恢复展开帧率监控栏")?;

    state.toggle_wide_id_column();
    assert!(state.is_wide_id_column());
    assert_workbench_frame(&mut window, &mut host, size, "切换虚拟表列宽")
}

fn assert_workbench_frame(
    window: &mut HeadlessWindow,
    host: &mut ViewHost,
    size: PhysicalSize,
    step: &str,
) -> anyhow::Result<()> {
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?, "{step}：未产生新帧");
    assert!(
        window.pixels().windows(2).any(|pair| pair[0] != pair[1]),
        "{step}：帧缓冲为空或纯色"
    );
    Ok(())
}

#[test]
fn headless_smoke_entrypoint_completes_with_populated_telemetry() -> anyhow::Result<()> {
    let config = parse_args(["--headless", "--software", "--target-fps", "120"])?;
    let snapshot = run_headless_smoke(&config)?;
    assert!(snapshot.total_frames() >= 14);
    assert!(!snapshot.history().is_empty());
    assert!(snapshot.avg_ms() >= 0.0);
    assert_eq!(snapshot.backend_label(), "Software");
    Ok(())
}

#[test]
fn animating_256_cards_reuses_the_mounted_view_and_layout() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz180,
        false,
    );
    state.set_stress_node_count(MAX_STRESS_NODES);
    state.toggle_fps_expanded();
    let mut observer = WorkbenchObserver::new(state.clone(), false);
    let mut host = build_view_host(graph, state);
    let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
    let mut window = HeadlessWindow::new(size, Color::rgb(15, 20, 28));
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?);
    let ui = host
        .ui()
        .ok_or_else(|| anyhow::anyhow!("missing mounted UI"))?;
    let grid = ui
        .find_by_key("stress-grid")
        .ok_or_else(|| anyhow::anyhow!("missing grid"))?;
    assert_eq!(ui.children(grid).map(<[_]>::len), Some(MAX_STRESS_NODES));
    let now = Instant::now();
    observer.on_presented(Backend::Software, window.stats(), now);
    if observer.on_frame(now) {
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    }
    let layouts = *host
        .ui()
        .ok_or_else(|| anyhow::anyhow!("missing mounted UI"))?
        .stats()
        .layouts();
    let deadline = observer
        .next_frame_deadline(now)
        .ok_or_else(|| anyhow::anyhow!("missing animation deadline"))?;
    assert!(observer.on_frame(deadline));
    assert!(!host.has_pending_work());
    observer.animate_view(
        host.ui_mut()
            .ok_or_else(|| anyhow::anyhow!("missing mounted UI"))?,
    )?;
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?);
    let ui = host
        .ui()
        .ok_or_else(|| anyhow::anyhow!("missing mounted UI"))?;
    assert_eq!(ui.find_by_key("stress-grid"), Some(grid));
    assert_eq!(*ui.stats().layouts(), layouts);
    assert_eq!(*ui.stats().last_geometry_nodes(), 0);
    Ok(())
}

#[test]
fn inspector_publishes_only_on_the_scheduled_hud_turn() -> anyhow::Result<()> {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let mut observer = WorkbenchObserver::new(state.clone(), true);
    let mut host = build_view_host(graph, state.clone());
    let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
    let mut window = HeadlessWindow::new(size, Color::rgb(15, 20, 28));
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?);
    let now = Instant::now();
    observer.on_presented(Backend::Software, window.stats(), now);
    observer.inspect_presented_view(
        host.ui()
            .ok_or_else(|| anyhow::anyhow!("missing mounted UI"))?,
        window.scene(),
        window.stats(),
        now,
    );
    assert!(!host.has_pending_work());
    assert!(state.telemetry().inspected_counts().is_none());
    let deadline = observer
        .next_frame_deadline(now)
        .ok_or_else(|| anyhow::anyhow!("missing animation deadline"))?;
    assert!(observer.on_frame(deadline + Duration::from_millis(100)));
    let (nodes, paint) = state
        .telemetry()
        .inspected_counts()
        .ok_or_else(|| anyhow::anyhow!("missing inspector sample"))?;
    assert!(nodes > 0 && paint > 0);
    assert_eq!(state.telemetry().last_frame_stats(), Some(window.stats()));
    Ok(())
}

#[test]
fn observer_hot_switches_modes_and_settles_to_zero_idle_without_self_loop() {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        false,
    );
    let mut observer = WorkbenchObserver::new(state.clone(), false);
    let t0 = Instant::now();

    // 持续模式下按目标帧率预约下一帧并推进动画相位。
    assert!(observer.next_frame_deadline(t0).is_some());
    assert!(observer.on_frame(t0));
    observer.on_presented(Backend::Software, FrameStats::default(), t0);

    // 热切换至按需空闲零提交模式。
    state.toggle_sampling_mode();
    let t_switch = t0 + Duration::from_millis(20);
    let hud_due = observer.next_frame_deadline(t_switch);
    assert_eq!(hud_due, Some(t_switch + ON_DEMAND_HUD_DEBOUNCE));

    // 防抖 HUD 同步帧呈现后，预约一次性 1s 空闲衰减。
    let t_hud = t_switch + ON_DEMAND_HUD_DEBOUNCE;
    assert!(observer.on_frame(t_hud));
    observer.on_presented(Backend::Software, FrameStats::default(), t_hud);
    let idle_due = observer.next_frame_deadline(t_hud);
    assert_eq!(idle_due, Some(t_switch + IDLE_DECAY_DELAY));

    // 空闲衰减执行并呈现后，彻底退回零空闲等待（返回 None，无自激循环）。
    let t_idle = t_switch + IDLE_DECAY_DELAY;
    let sink = Arc::new(apex::log::TestSink::new());
    let config = apex::log::Config::new().with_level(apex::log::Level::Info);
    apex::log::with_scoped_sink(config, sink.clone(), || {
        assert!(observer.on_frame(t_idle));
        assert!(state.telemetry().is_idle());
        assert!((state.telemetry().live_fps() - 0.0).abs() < f64::EPSILON);
        assert!(
            sink.snapshot().is_empty(),
            "the idle HUD has not presented yet"
        );

        observer.on_presented(Backend::Software, FrameStats::default(), t_idle);
        let events = sink.snapshot();
        assert_eq!(events.len(), 1);
        assert!(events[0].message().contains("zero-idle standby"));
        assert_eq!(events[0].field("total_frames"), Some("0"));
        assert_eq!(events[0].field("gpu_submissions"), Some("0"));
    });
    assert_eq!(observer.next_frame_deadline(t_idle), None);

    // 请求重置采样并热切回持续模式，同一轮立即重新预约帧截止时间。
    state.request_telemetry_reset();
    state.toggle_sampling_mode();
    let t_resume = t_idle + Duration::from_millis(50);
    assert!(observer.next_frame_deadline(t_resume).is_some());
    assert_eq!(observer.snapshot().sample_count(), 0);
}

#[test]
fn root_src_has_zero_external_pub_struct_fields() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src_dir = manifest_dir.join("src");
    let mut files = Vec::new();
    collect_rs_files(&src_dir, &mut files);
    assert!(!files.is_empty(), "expected Rust source files under src/");

    let mut violations = Vec::new();
    for file in files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        for (idx, line) in content.lines().enumerate() {
            if has_external_pub_field(line) {
                violations.push(format!("{}:{}: {}", file.display(), idx + 1, line.trim()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "Found forbidden external `pub` struct fields in src/:\n{}",
        violations.join("\n")
    );
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn has_external_pub_field(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with('#') {
        return false;
    }
    if let Some(rest) = trimmed.strip_prefix("pub ") {
        let rest = rest.trim_start();
        let non_field = [
            "fn ",
            "async ",
            "const ",
            "static ",
            "struct ",
            "enum ",
            "trait ",
            "type ",
            "mod ",
            "use ",
            "extern ",
            "unsafe ",
            "macro_rules!",
        ];
        if non_field.iter().any(|prefix| rest.starts_with(prefix)) {
            return false;
        }
        if let Some(colon) = rest.find(':') {
            let ident = rest[..colon].trim();
            if !ident.is_empty()
                && ident.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !ident.starts_with(|c: char| c.is_ascii_digit())
            {
                return true;
            }
        }
    }
    false
}
