//! V1 tests for TokenSet V3 (Elevation/MotionTokens/ControlMetrics/9-tier TypeRole),
//! CSS StyleEngine runtime matching + StyleReason cache + SCSS compiler, Element rich_text /
//! ellipsis / line_clamp / links, and 200+ IconRegistry SVG icon set.

use std::collections::BTreeMap;

use apex::components::css::{StyleEngine, StyleReason, compile_scss};
use apex::components::{
    ColorToken, ControlMetrics, Elevation, IconId, IconRegistry, MotionTokens, RichTextModel,
    TextOverflow, TextSpan, Theme, TokenSet, TypeRole,
};
use apex::core::Color;

#[test]
fn token_v3_covers_5_elevations_motion_metrics_9_type_roles_and_css_export() {
    let tokens = TokenSet::default_light();
    assert_eq!(tokens.elevation().levels().len(), 5);
    assert_eq!(tokens.elevation().level(0).blur(), 0.0);
    assert!(tokens.elevation().level(4).blur() > tokens.elevation().level(1).blur());

    let motion: &MotionTokens = tokens.motion();
    assert_eq!(motion.fast().as_millis(), 150);
    assert_eq!(motion.normal().as_millis(), 250);
    assert_eq!(motion.slow().as_millis(), 400);
    assert!((motion.standard().sample(0.5) - 0.5).abs() < 0.45);

    let metrics: &ControlMetrics = tokens.metrics();
    assert_eq!(metrics.control_sm(), 24.0);
    assert_eq!(metrics.control_md(), 32.0);
    assert_eq!(metrics.control_lg(), 40.0);
    assert_eq!(metrics.icon_sm(), 16.0);
    assert_eq!(metrics.icon_md(), 20.0);
    assert_eq!(metrics.icon_lg(), 24.0);

    // 9 级固定字号（12..=68px）+ 绝对行高。
    assert_eq!(TypeRole::ALL.len(), 9);
    assert_eq!(tokens.type_spec(TypeRole::Caption).size(), 12.0);
    assert_eq!(tokens.type_spec(TypeRole::DisplayLg).size(), 68.0);
    assert!(
        tokens.type_spec(TypeRole::Body).line_height() > tokens.type_spec(TypeRole::Body).size()
    );

    let css = tokens.to_css_vars(&Theme::LIGHT);
    assert!(css.contains("--apex-color-action:"));
    assert!(css.contains("--apex-motion-fast: 150ms;"));
    assert!(css.contains("--apex-control-md: 32px;"));
    let _elev = Elevation::dark();
}

#[test]
fn style_engine_inverted_index_reason_cache_and_scss_compiler_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. SCSS 编译（$变量、@mixin/@include、嵌套 &）。
    let scss = r#"
$primary: #2358b2;
@mixin pad-md {
  padding: 8px;
}
.el-button {
  @include pad-md;
  color: $primary;
  &:hover {
    background: #1c499b;
  }
}
"#;
    let compiled = compile_scss(scss, &BTreeMap::new())?;
    assert!(compiled.contains(".el-button"));
    assert!(compiled.contains("padding: 8px;"));
    assert!(compiled.contains("color: #2358b2;"));
    assert!(compiled.contains(".el-button:hover"));

    // 2. StyleEngine 倒排索引匹配 10,000 节点并验证 StyleReason 缓存。
    let mut engine = StyleEngine::parse(&compiled)?;
    let mut matched_hover = 0usize;
    for i in 0..10_000 {
        let hovered = i % 2 == 0;
        let style = engine.resolve_for("button", &["el-button"], hovered, false, false);
        if style.background().is_some() {
            matched_hover += 1;
        }
    }
    assert_eq!(matched_hover, 5_000);
    engine.mark_reason(42, StyleReason::StateChanged);
    assert!(engine.dirty_nodes(StyleReason::StateChanged).contains(&42));
    Ok(())
}

#[test]
fn rich_text_clamping_links_and_200_builtin_icon_registry_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 行内富文本 + 链接命中 + 两行省略号夹取。
    let rich = RichTextModel::new(vec![
        TextSpan::new("Apex "),
        TextSpan::new("Documentation")
            .with_link("https://apex.dev/docs")
            .with_underline(true),
        TextSpan::new(" provides high-performance native rendering for desktop apps."),
    ])
    .with_overflow(TextOverflow::LineClamp(2));

    let clamped = rich.layout_clamped(24);
    assert_eq!(clamped.lines().len(), 2);
    assert!(clamped.lines()[1].ends_with('…'));
    assert_eq!(rich.hit_test_link(8), Some("https://apex.dev/docs"));
    let _el = rich.to_element(&Theme::LIGHT);

    // 2. 内置 200+ SVG 路径图标注册表 + 三尺寸 tint 缓存 + 安全消毒自定义图标。
    let mut icons = IconRegistry::with_builtins();
    assert!(icons.len() >= 200);
    assert!(icons.get(IconId::named("search")).is_some());
    assert!(icons.get(IconId::named("settings")).is_some());
    let key1 = icons.cache_raster_key(IconId::named("search"), 20, Color::rgb(28, 35, 47))?;
    let key2 = icons.cache_raster_key(IconId::named("search"), 20, Color::rgb(28, 35, 47))?;
    assert_eq!(key1, key2);
    assert_eq!(icons.cache_hits(), 1);
    icons.register_sanitized_svg("custom.star", "<svg viewBox=\"0 0 24 24\"><path d=\"M12 2L15 9H22L16 14L18 21L12 17L6 21L8 14L2 9H9Z\"/><script>alert(1)</script></svg>")?;
    assert!(icons.get(IconId::named("custom.star")).is_some());
    let _tok = ColorToken::Action;
    Ok(())
}
