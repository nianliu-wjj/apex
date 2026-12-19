//! Workbench pixel regressions for all tab, theme and HUD combinations.

use std::path::Path;

use anyhow::Context as _;
use apex::core::{Color, PhysicalSize};
use apex::reactive::Reactive;
use apex::runtime::{HeadlessWindow, ViewHost};
use apex_test::{GoldenDiff, compare_golden};
use apex_workbench::app::{WINDOW_HEIGHT, WINDOW_WIDTH, build_view_host};
use apex_workbench::state::{WorkbenchState, WorkbenchTab};
use apex_workbench::telemetry::{SamplingMode, TargetRefreshRate};

fn mount() -> (WorkbenchState, ViewHost, HeadlessWindow) {
    let graph = Reactive::default();
    let state = WorkbenchState::new(
        &graph,
        SamplingMode::Continuous,
        TargetRefreshRate::Hz120,
        true,
    );
    let host = build_view_host(graph, state.clone());
    let window = HeadlessWindow::new(
        PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT),
        Color::rgb(15, 20, 28),
    );
    (state, host, window)
}

fn configure(state: &WorkbenchState, tab: WorkbenchTab, dark: bool, expanded: bool) {
    state.set_active_tab(tab);
    if state.is_dark_theme() != dark {
        state.toggle_theme();
    }
    if state.is_fps_expanded() != expanded {
        state.toggle_fps_expanded();
    }
}

fn platform_golden_dir() -> &'static str {
    if cfg!(target_os = "macos") {
        "workbench-macos"
    } else if cfg!(target_os = "windows") {
        "workbench-windows"
    } else {
        "workbench-linux"
    }
}

#[test]
fn workbench_visual_matrix() -> anyhow::Result<()> {
    let size = PhysicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT);
    let (state, mut host, mut actual) = mount();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/goldens")
        .join(platform_golden_dir());
    let golden = match std::env::var("APEX_WORKBENCH_GOLDEN").as_deref() {
        Ok("update") => Some("update"),
        Ok("check") => Some("check"),
        Ok("skip") => None,
        Ok(other) => anyhow::bail!("unknown APEX_WORKBENCH_GOLDEN mode: {other}"),
        // 缺省默认走 check：缺失平台基线目录时显式报错，避免静默退回自比。
        Err(_) => Some("check"),
    };
    if golden == Some("check") && !directory.is_dir() {
        anyhow::bail!(
            "missing baseline directory {}; run APEX_WORKBENCH_GOLDEN=update on this platform",
            directory.display()
        );
    }
    let diff = GoldenDiff::default();
    for tab in [
        WorkbenchTab::StressLab,
        WorkbenchTab::ComponentLab,
        WorkbenchTab::VirtualTable,
    ] {
        for dark in [true, false] {
            for expanded in [true, false] {
                let name = format!(
                    "{}-{}-{}.png",
                    tab.index(),
                    if dark { "dark" } else { "light" },
                    if expanded { "expanded" } else { "collapsed" }
                );
                configure(&state, tab, dark, expanded);
                actual.update_scene(|scene| host.sync(scene, size, 1.0))?;
                assert!(actual.render()?);
                assert!(!actual.render()?);

                let (fresh_state, mut fresh_host, mut fresh) = mount();
                configure(&fresh_state, tab, dark, expanded);
                fresh.update_scene(|scene| fresh_host.sync(scene, size, 1.0))?;
                assert!(fresh.render()?);
                let report = compare_golden(size, actual.pixels(), fresh.pixels(), &diff);
                assert!(report.passed(), "{name}: {report:?}");

                let path = directory.join(&name);
                match golden {
                    Some("update") => {
                        std::fs::create_dir_all(&directory)?;
                        let rgb: Vec<_> = fresh
                            .pixels()
                            .iter()
                            .flat_map(|pixel| {
                                [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]
                            })
                            .collect();
                        image::save_buffer(
                            path,
                            &rgb,
                            WINDOW_WIDTH,
                            WINDOW_HEIGHT,
                            image::ColorType::Rgb8,
                        )?;
                    }
                    Some("check") => {
                        let expected = image::open(&path)
                            .with_context(|| format!("missing baseline {}", path.display()))?
                            .to_rgb8();
                        assert_eq!(expected.dimensions(), (WINDOW_WIDTH, WINDOW_HEIGHT));
                        let pixels: Vec<_> = expected
                            .pixels()
                            .map(|rgb| u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]))
                            .collect();
                        let report = compare_golden(size, actual.pixels(), &pixels, &diff);
                        assert!(report.passed(), "{name}: {report:?}");
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
