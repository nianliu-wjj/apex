//! D1 样式引擎全量补齐验证：
//! - `@theme` / `@utility` / `@custom-variant` 真实接入 `UtilityCompiler::evaluate`
//! - `DesignSystem::Shadcn` 语义色与缺失核心 Tailwind 工具类（margin/percent/border/position/inset/aspect/object-fit/gradient/animate/fill/stroke/drop-shadow/form-*）
//! - `token!` 宏与扩展后的 `style!` 宏
//! - CSS 格式化器与 Galaxy 103 Pattern 库

use apex::components::css::{
    DesignSystem, GALAXY_PATTERNS, StylePreset, StyleState, TailwindDirectives, UtilityCompiler,
    format_css, pattern_css,
};
use apex::components::{ColorToken, Element, style, token, view};

#[test]
fn tailwind_v4_directives_are_wired_into_compiler_evaluation() {
    let css = r#"
        @theme {
            --color-brand: #112233;
            --spacing-hero: 42px;
            --radius-pill: 18px;
        }
        @utility glass-box {
            padding: 14px;
            border-radius: var(--radius-pill);
            background-color: var(--color-brand);
        }
        @custom-variant night { &:where(.dark, .dark *); }
    "#;
    let directives = TailwindDirectives::parse(css);
    let mut preset = StylePreset::for_system(DesignSystem::Shadcn);
    let imported = preset.import_directives(&directives);
    assert!(imported >= 5);
    let compiler = UtilityCompiler::new(preset);

    let light = compiler.evaluate(
        "glass-box m-4 w-1/2 h-full aspect-video object-cover font-mono animate-spin fill-primary stroke-destructive border-2 border-border bg-gradient-to-r from-blue-500 to-emerald-500",
        &StyleState::new(),
    );
    assert_eq!(light.padding(), [Some(14.0); 4]);
    assert_eq!(light.radius(), Some(18.0));
    assert_eq!(light.margin(), [Some(16.0); 4]);
    assert_eq!(light.width_percent(), Some(0.5));
    assert_eq!(light.height_percent(), Some(1.0));
    assert!(
        light
            .aspect_ratio()
            .is_some_and(|r| (r - 16.0 / 9.0).abs() < 1e-4)
    );
    assert_eq!(light.object_fit(), Some("cover"));
    assert_eq!(light.font_family(), Some("mono"));
    assert_eq!(light.animation_preset(), Some("spin"));
    assert!(light.fill_color().is_some());
    assert!(light.stroke_color().is_some());
    assert!(light.ring().is_some());
    assert!(light.background_fill().is_some());

    // `@custom-variant night` 真正参与变体求值。
    let dark_state = StyleState::new().with_environment(true, false, false, false);
    let night_hit = compiler.evaluate("night:p-hero", &dark_state);
    assert_eq!(night_hit.padding(), [Some(42.0); 4]);
    let day_miss = compiler.evaluate("night:p-hero", &StyleState::new());
    assert_eq!(day_miss.padding(), [None; 4]);
}

#[test]
fn token_and_extended_style_macros_work_seamlessly() {
    assert_eq!(token!(color.primary), ColorToken::Action);
    assert_eq!(token!(color.danger), ColorToken::Danger);
    let _el: Element = view! {
        Text(styled: style! {
            padding: 12;
            font_size: 16;
            font_weight: 600;
            opacity: 0.9;
            elevation: 2;
            foreground_token: token!(color.primary);
        }) { "Apex D1" }
    };
    assert_eq!(GALAXY_PATTERNS.len(), 103);
    assert!(pattern_css("moose", true).is_some());
    assert!(format_css(".a{padding:4px}").contains("  padding: 4px;"));
}
