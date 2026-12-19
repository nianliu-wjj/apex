//! 布局与排版工具类的端到端回归：`display`/`flex`/`overflow`/`grid`/文字类必须
//! 真正落到 Taffy 布局与绘制路径，而不只是被解析出来。

use apex::components::Element;
use apex::components::css::{
    DisplayKind, StyleState, TextAlignKind, TextTransformKind, UtilityCompiler,
};

fn evaluate(classes: &str) -> apex::components::css::ResolvedUtilityStyle {
    UtilityCompiler::default().evaluate(classes, &StyleState::new())
}

#[test]
fn layout_tokens_resolve_to_concrete_values() {
    let resolved = evaluate("flex flex-col items-center justify-between gap-2");
    assert_eq!(resolved.display(), Some(DisplayKind::Flex));
    assert_eq!(
        resolved.flex_direction(),
        Some(apex::layout::style::FlexDirection::Column)
    );
    assert_eq!(
        resolved.align_items(),
        Some(apex::layout::style::AlignItems::CENTER)
    );
    assert_eq!(
        resolved.justify_content(),
        Some(apex::layout::style::JustifyContent::SPACE_BETWEEN)
    );
    assert_eq!(resolved.gap(), Some(8.0));
}

#[test]
fn overflow_grid_and_spans_are_parsed() {
    let resolved = evaluate("overflow-hidden grid grid-cols-3 col-span-2");
    assert_eq!(
        resolved.overflow(),
        Some([
            apex::layout::style::Overflow::Hidden,
            apex::layout::style::Overflow::Hidden
        ])
    );
    assert_eq!(resolved.grid_columns(), Some(3));
    assert_eq!(resolved.column_span(), Some(2));
    // `grid-cols-13` 超出 1..=12，应被拒绝。
    assert_eq!(evaluate("grid-cols-13").grid_columns(), None);
}

#[test]
fn flex_grow_shrink_and_self_alignment() {
    let resolved = evaluate("grow shrink-0 self-end");
    assert_eq!(resolved.flex_grow(), Some(1.0));
    assert_eq!(resolved.flex_shrink(), Some(0.0));
    assert_eq!(
        resolved.align_self(),
        Some(apex::layout::style::AlignSelf::END)
    );
}

#[test]
fn text_utilities_resolve_alignment_case_and_decoration() {
    let resolved = evaluate("text-center uppercase underline italic");
    assert_eq!(resolved.text_align(), Some(TextAlignKind::Center));
    assert_eq!(
        resolved.text_transform(),
        Some(TextTransformKind::Uppercase)
    );
    assert_eq!(
        resolved.decoration(),
        Some(apex::components::css::DecorationKind::Underline)
    );
    assert_eq!(resolved.italic(), Some(true));
}

#[test]
fn leading_tracking_and_clamp_resolve() {
    let resolved = evaluate("leading-relaxed tracking-wide line-clamp-3");
    assert_eq!(resolved.leading(), Some(1.625));
    assert_eq!(resolved.tracking(), Some(0.4));
    assert_eq!(resolved.line_clamp(), Some(3));
    assert!(evaluate("truncate").truncate());
    assert_eq!(evaluate("line-clamp-none").line_clamp(), Some(0));
}

#[test]
fn element_applies_layout_tokens_to_taffy_style() {
    let element =
        Element::row([]).classes("flex-col items-center justify-between gap-4 overflow-hidden");
    // `classes` 把布局令牌直接写进 Taffy Style。
    assert_eq!(
        element.layout_style().display,
        apex::layout::style::Display::Flex
    );
    assert_eq!(
        element.layout_style().flex_direction,
        apex::layout::style::FlexDirection::Column
    );
    assert_eq!(
        element.layout_style().align_items,
        apex::layout::style::AlignItems::CENTER
    );
    assert_eq!(
        element.layout_style().justify_content,
        apex::layout::style::JustifyContent::SPACE_BETWEEN
    );
}

#[test]
fn element_grid_classes_build_tracks_and_spans() {
    let element = Element::row([]).classes("grid grid-cols-2 col-span-2");
    let style = element.layout_style();
    assert_eq!(style.display, apex::layout::style::Display::Grid);
    assert_eq!(style.grid_template_columns.len(), 1);
    assert!(matches!(
        style.grid_column.start,
        apex::layout::style::GridPlacement::Span(2)
    ));
}

#[test]
fn element_hidden_class_disables_display() {
    let element = Element::row([]).classes("hidden");
    assert_eq!(
        element.layout_style().display,
        apex::layout::style::Display::None
    );
}

#[test]
fn element_text_classes_reach_paint_style() {
    let element = Element::text("Hello").classes("uppercase tracking-wide leading-tight");
    assert_eq!(
        element.text_transform_value(),
        apex::components::TextTransform::Uppercase
    );
    assert_eq!(element.letter_spacing_value(), 0.4);
    assert_eq!(
        element.line_height_value(),
        apex::text::TextLineHeight::relative(1.25)
    );
}

#[test]
fn text_center_class_enables_centered_lines() {
    let element = Element::text("Centered").classes("text-center");
    assert!(element.centers_text());
}

#[test]
fn theme_directives_feed_the_compiler_preset() {
    use apex::components::css::TailwindDirectives;

    let css = r"
@theme {
  --color-brand: #0f172a;
  --radius-card: 14px;
}
@utility tab-4 { tab-size: 4; }
";
    let directives = TailwindDirectives::parse(css);
    let mut compiler = UtilityCompiler::default();
    let imported = compiler.preset_mut().import_directives(&directives);
    assert_eq!(imported, 3);
    assert_eq!(
        compiler
            .preset_mut()
            .theme_namespace("color")
            .get("brand")
            .map(String::as_str),
        Some("#0f172a")
    );
    assert!(
        compiler
            .preset_mut()
            .custom_utilities()
            .contains_key("tab-4")
    );
}

#[test]
fn builtin_icons_use_real_geometry_not_a_shared_template() {
    use apex::components::IconRegistry;
    use std::collections::HashSet;

    let registry = IconRegistry::with_builtins();
    assert!(
        registry.len() >= 360,
        "expected at least 360 builtin icons, got {}",
        registry.len()
    );

    // 真实几何的判据：路径集合的去重数量必须远大于 1。
    // 早期实现给 211 个名字共用同一条模板路径，这里会退化到 1。
    let mut distinct: HashSet<String> = HashSet::new();
    for icon in apex::icons::ICONS {
        distinct.insert(icon.path().to_owned());
    }
    assert!(
        distinct.len() > 300,
        "expected >300 distinct icon geometries, got {}",
        distinct.len()
    );

    // 抽查几个常见图标都有非占位路径。
    for name in ["search", "settings", "home"] {
        let id = apex::components::IconId::named(name);
        assert!(registry.get(id).is_some(), "missing {name}");
    }
}

#[test]
fn aspect_ratio_builder_sets_taffy_ratio_and_ignores_invalid() {
    let element = Element::row([]).width(200.0).aspect_ratio(16.0 / 9.0);
    let ratio = element.layout_style().aspect_ratio;
    assert!(ratio.is_some());
    assert!((ratio.unwrap_or(0.0) - 16.0 / 9.0).abs() < 1e-6);

    // 非有限或非正的值不应写入布局样式。
    for bad in [0.0_f32, -1.0, f32::NAN, f32::INFINITY] {
        let element = Element::row([]).aspect_ratio(bad);
        assert!(
            element.layout_style().aspect_ratio.is_none(),
            "aspect_ratio({bad}) should be ignored"
        );
    }
}

#[test]
fn line_clamp_and_truncate_cap_block_height_and_clip() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::Ui;
    use apex::core::PhysicalSize;
    use apex::text::TextSystem;

    /// 同一段长文本在给定类名下的最终布局高度。
    fn height_with(class_list: &str) -> Result<f32, Box<dyn std::error::Error>> {
        let mut scene = apex::scene::Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(
            &mut scene,
            Element::text("one two three four five six seven eight nine ten eleven twelve")
                .classes(class_list)
                .width(80.0)
                .key("probe"),
        )?;
        ui.sync(&mut scene, PhysicalSize::new(200, 200), 1.0)?;
        let node = ui.find_by_key("probe").ok_or("probe node")?;
        let bounds = ui.bounds(node).ok_or("bounds")?;
        Ok(bounds.size()[1])
    }

    let unclamped = height_with("leading-tight")?;
    let clamped = height_with("line-clamp-2 leading-tight")?;
    let truncated = height_with("truncate leading-tight")?;

    // 长文本在 80 逻辑像素宽度下必然折成多行。
    assert!(
        unclamped > 45.0,
        "expected multi-line height, got {unclamped}"
    );
    // 两行 × 20px（16 字号 × 1.25）为上限。
    assert!(
        clamped <= 40.5 && clamped < unclamped,
        "line-clamp-2 should cap near 40px, got {clamped} (unclamped {unclamped})"
    );
    // 单行上限 20px。
    assert!(
        truncated <= 20.5 && truncated < clamped,
        "truncate should cap near 20px, got {truncated}"
    );
    Ok(())
}

#[test]
fn ui_response_aggregates_hover_press_focus_and_disabled() -> Result<(), Box<dyn std::error::Error>>
{
    use apex::components::Ui;
    use apex::core::{PhysicalSize, Point};
    use apex::text::TextSystem;

    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, Element::button("Go", || {}).key("btn"))?;
    ui.sync(&mut scene, PhysicalSize::new(200, 120), 1.0)?;
    let id = ui.find_by_key("btn").ok_or("button")?;

    // 初始：无交互。
    let idle = ui.response(id).ok_or("response")?;
    assert!(!idle.hovered());
    assert!(!idle.pressed());
    assert!(!idle.was_clicked());

    // 悬停：把指针移到按钮中心。
    let bounds = ui.bounds(id).ok_or("bounds")?;
    let [left, top, right, bottom] = bounds.edges();
    let center = Point::new(
        f64::from((left + right) * 0.5),
        f64::from((top + bottom) * 0.5),
    );
    ui.pointer_input(apex::components::PointerInput::Move, Some(center))?;
    ui.sync(&mut scene, PhysicalSize::new(200, 120), 1.0)?;
    let hovered = ui.response(id).ok_or("response")?;
    assert!(
        hovered.hovered(),
        "pointer over the button must report hover"
    );
    assert!(hovered.shows_hover());

    // 按下。
    ui.pointer_input(
        apex::components::PointerInput::Down { extend: false },
        Some(center),
    )?;
    let pressed = ui.response(id).ok_or("response")?;
    assert!(pressed.pressed(), "pointer down must report pressed");
    ui.pointer_input(apex::components::PointerInput::Up, Some(center))?;

    // 不存在的节点返回 None。
    assert!(ui.response(apex::scene::NodeId::default()).is_none());
    Ok(())
}

#[test]
fn ui_theme_transition_drives_theme_over_time() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::{Theme, Ui};
    use apex::text::TextSystem;
    use std::time::{Duration, Instant};

    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_theme(Theme::LIGHT);
    ui.set_view(&mut scene, Element::row([]))?;

    let t0 = Instant::now();
    let mut transition = ui.begin_theme_transition(Theme::DARK, t0);
    assert!(transition.is_running());
    assert_eq!(transition.from(), Theme::LIGHT);
    assert_eq!(transition.to(), Theme::DARK);
    assert_eq!(transition.duration(), Duration::from_millis(200));

    // 中途采样：应用为中间主题。
    let mid = transition
        .sample(t0 + Duration::from_millis(100))
        .ok_or("mid theme")?;
    ui.set_theme(mid);
    let mid_surface = mid.color(apex::components::ColorToken::Surface);
    assert_ne!(
        mid_surface,
        Theme::LIGHT.color(apex::components::ColorToken::Surface)
    );
    assert_ne!(
        mid_surface,
        Theme::DARK.color(apex::components::ColorToken::Surface)
    );

    // 结束后回到目标主题，且不再排帧。
    let end = transition
        .sample(t0 + Duration::from_millis(250))
        .ok_or("end theme")?;
    ui.set_theme(end);
    assert_eq!(end, Theme::DARK);
    assert!(transition.next_deadline().is_none());
    Ok(())
}

#[test]
fn text_alignment_reaches_the_shaper_for_all_four_modes() -> Result<(), Box<dyn std::error::Error>>
{
    use apex::components::Ui;
    use apex::core::{Color, PhysicalSize};
    use apex::text::{LineAlignment, TextSystem};

    /// 同一段短文本在宽容器里按给定对齐渲染出的像素。
    fn pixels_for(class_list: &str) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
        let mut scene = apex::scene::Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::new())?;
        ui.set_view(
            &mut scene,
            Element::text("abc")
                .classes(class_list)
                .width(200.0)
                .key("label"),
        )?;
        ui.sync(&mut scene, PhysicalSize::new(220, 60), 1.0)?;

        let mut items = Vec::new();
        scene.collect_paint_items(&mut items);
        let mut framebuffer = apex::software::Framebuffer::default();
        framebuffer.draw(
            PhysicalSize::new(220, 60),
            Color::rgb(255, 255, 255),
            1.0,
            &items,
        )?;
        Ok(framebuffer.pixels().to_vec())
    }

    let left = pixels_for("text-left")?;
    let center = pixels_for("text-center")?;
    let right = pixels_for("text-right")?;
    assert_ne!(left, center, "text-left 与 text-center 必须产生不同像素");
    assert_ne!(center, right, "text-center 与 text-right 必须产生不同像素");
    assert_ne!(left, right, "text-left 与 text-right 必须产生不同像素");

    // Element 把四种 CSS 值映射到 TextStyle 的四态。
    for (class_list, expected) in [
        ("text-left", LineAlignment::Start),
        ("text-center", LineAlignment::Center),
        ("text-right", LineAlignment::End),
        ("text-justify", LineAlignment::Justify),
    ] {
        let element = Element::text("abc").classes(class_list);
        assert_eq!(
            element.alignment_value(),
            Some(expected),
            "{class_list} should map to {expected:?}"
        );
    }
    Ok(())
}

#[test]
fn transform_filter_and_transition_utilities_resolve() -> Result<(), Box<dyn std::error::Error>> {
    use apex::components::css::{FilterOp, TransformOp, TransitionOp};
    let bounds = apex::core::Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("bounds")?;
    let small = apex::core::Rect::from_xywh(0.0, 0.0, 10.0, 10.0).ok_or("small")?;

    // translate：间距键按 4px 基数（4 → 16px）。
    let moved = evaluate("translate-x-4 translate-y-2");
    let (translate, scale) = moved.transform().components(bounds);
    assert_eq!(translate, [16.0, 8.0]);
    assert_eq!(scale, [1.0, 1.0]);

    // 分数形式：1/2 表示元素宽的一半。
    let half = evaluate("translate-x-1/2");
    let (translate, _) = half.transform().components(bounds);
    assert_eq!(
        translate[0], 50.0,
        "fractional translate is 1/2 of the width"
    );

    // scale：百分数书写。
    let scaled = evaluate("scale-125");
    let (_, scale) = scaled.transform().components(small);
    assert!((scale[0] - 1.25).abs() < 1e-6);
    assert!((scale[1] - 1.25).abs() < 1e-6);

    // 单轴缩放不影响另一轴。
    let axis_scaled = evaluate("scale-x-50");
    let (_, scale) = axis_scaled.transform().components(small);
    assert!((scale[0] - 0.5).abs() < 1e-6);
    assert!((scale[1] - 1.0).abs() < 1e-6, "scale-x must not touch y");

    // filter 链。
    let filtered = evaluate("grayscale blur-md");
    assert!(filtered.filter().grayscale() > 0.9);
    assert!(filtered.filter().blur() > 0.0);

    // transition。
    let transitioned = evaluate("transition-colors duration-200 ease-out");
    assert!(transitioned.transition().colors());
    assert!(!transitioned.transition().transform());

    // 无法解析的值不应误命中。
    assert!(evaluate("translate-x-nonsense").transform().is_identity());
    let _ = (
        TransformOp::Translate {
            axis: 0,
            shift: apex::components::css::AxisShift::new(0.0, 0.0),
        },
        FilterOp::None,
        TransitionOp::All,
    );
    Ok(())
}
