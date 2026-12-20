//! V5 tests for:
//! 1. Zero hardcoded `Color::rgb` token linter across `apex/src/components` (outside palette/tokens/CSS/ColorPicker/tests);
//! 2. `Ui` incremental `MeasurementCache` hits & isolated relayout boundaries (`DirtyBoundary`);
//! 3. Zero-mutation steady frame invariance.

use std::fs;
use std::path::{Path, PathBuf};

use apex::components::{Element, Ui};
use apex::core::PhysicalSize;
use apex::scene::Scene;
use apex::text::TextSystem;

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_rs(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

#[test]
fn token_linter_enforces_zero_hardcoded_color_rgb_in_component_modules() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src_root = manifest.join("src").join("components");
    let mut files = Vec::new();
    collect_rs(&src_root, &mut files);

    // 白名单仅限调色板/主题生成器、阴影令牌定义、CSS 色彩解析/插值器、ColorPicker 交互滑块构造、以及单元测试模块。
    let allowed_suffixes = [
        "theme.rs",
        "theme_editor.rs",
        "tokens.rs",
        "tests.rs",
        "css\\stylesheet.rs",
        "css/stylesheet.rs",
        "css\\less.rs",
        "css/less.rs",
        "css\\animation.rs",
        "css/animation.rs",
        "css\\runtime.rs",
        "css/runtime.rs",
        "widgets\\inputs.rs",
        "widgets/inputs.rs",
        // 滤镜 / 过渡工具类与 CSS 解析器同属「把作者写下的任意颜色映射到绘制」的路径：
        // `filter.rs` 里的 `Color::rgb(channel(..))` 是把输入通道重组的运行时计算，
        // `transition.rs` 与测试中的字面量是插值夹具。真正的设计 token 仍由
        // `ColorToken`/`Theme` 解析，理由与 `css/stylesheet.rs` 列入清单一致。
        "css\\filter.rs",
        "css/filter.rs",
        "css\\transition.rs",
        "css/transition.rs",
        // JALXAML 与 DTCG 主题导入器的 `#rrggbb` 文本解析产生数据驱动的用户令牌颜色值，
        // 而非组件硬编码调色板，因此按与 CSS/主题解析器相同理由列入允许清单。
        "jalium_xaml.rs",
        "theme_dtcg.rs",
        "theme_import.rs",
    ];

    let mut violations = Vec::new();
    for file in files {
        let rel = file
            .strip_prefix(&src_root)
            .unwrap_or(&file)
            .to_string_lossy()
            .to_string();
        if allowed_suffixes.iter().any(|s| rel.ends_with(s)) {
            continue;
        }
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            if trimmed.contains("Color::rgb(") {
                violations.push(format!("{rel}:{}: {trimmed}", idx + 1));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "Found hardcoded Color::rgb literals outside palette/token/CSS allowlist:\n{}",
        violations.join("\n")
    );
}

#[test]
fn ui_wires_measurement_cache_relayout_boundaries_and_steady_frame_invariance()
-> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let make_view = |dynamic_label: &str, sibling_gap: f32| {
        Element::row([
            Element::scroll([Element::column([
                Element::text(dynamic_label).key("dyn"),
                Element::text("Stable Scroll Row 1").key("s1"),
                Element::text("Stable Scroll Row 2").key("s2"),
            ])])
            .width(240.0)
            .height(160.0)
            .key("scroll-domain"),
            Element::column([
                Element::text("Sibling A").key("sib-a"),
                Element::text("Sibling B").key("sib-b"),
                Element::text("Sibling C").key("sib-c"),
            ])
            .gap(sibling_gap)
            .width(240.0)
            .height(160.0)
            .key("sibling-panel"),
        ])
        .width(500.0)
        .height(200.0)
    };

    ui.set_view(&mut scene, make_view("Frame 0", 4.0))?;
    let vp = PhysicalSize::new(600, 300);
    ui.sync(&mut scene, vp, 1.0)?;

    // 验证定宽定高的 Scroll 视口已被自动注册为 DirtyBoundary 布局域。
    let root_view = ui.view().ok_or("missing root view")?;
    let scroll_id = ui
        .children(root_view)
        .and_then(|c| c.first().copied())
        .ok_or("missing scroll child")?;
    let boundary = ui.dirty_boundary(scroll_id).ok_or("missing boundary")?;
    assert!(boundary.is_relayout_boundary());
    assert!(boundary.is_repaint_boundary());

    let rev_steady = scene.revision();
    // 稳态帧：无变更 sync 零场景变动、零重排。
    ui.sync(&mut scene, vp, 1.0)?;
    assert_eq!(scene.revision(), rev_steady);

    let full_nodes = ui.last_layout_pass_nodes();
    // 仅更新滚动域内一条文本：局部域增量重排，节点数严格小于全树。
    ui.set_view(&mut scene, make_view("Frame 1", 4.0))?;
    ui.sync(&mut scene, vp, 1.0)?;
    let partial_nodes = ui.last_layout_pass_nodes();
    assert!(partial_nodes < full_nodes);

    // 修改兄弟容器的 gap 促使 Taffy 重新测量子文本，未变文本节点在相同 (node, rev, known, avail_width) 约束下命中 MeasurementCache。
    ui.set_view(&mut scene, make_view("Frame 1", 8.0))?;
    ui.sync(&mut scene, vp, 1.0)?;
    let (hits, misses) = ui.measure_cache_stats();
    assert!(hits > 0 && misses > 0);
    Ok(())
}
