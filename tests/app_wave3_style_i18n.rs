//! Wave 3 样式引擎、动态 shadcn Token、ThemeImport oklch/hsl 与 Fluent 组件 i18n 接线测试。

use apex::components::css::{
    DesignSystem, StyleEngine, StyleState, TransformOp, TransformSpec, UtilityCompiler,
    resolve_shadcn_semantic_token,
};
use apex::components::{ColorToken, Theme, import_shadcn_theme};
use apex::core::{Color, Rect};

#[test]
fn shadcn_32_semantic_tokens_rotate_and_design_system_presets_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 全部 32 个 shadcn 语义名含 chart-1..5 与 sidebar* 均映射到动态 ColorToken。
    for (name, expected) in [
        ("background", ColorToken::Canvas),
        ("foreground", ColorToken::Text),
        ("primary", ColorToken::Action),
        ("primary-foreground", ColorToken::OnAction),
        ("destructive", ColorToken::Danger),
        ("border", ColorToken::Stroke),
        ("chart-1", ColorToken::Chart1),
        ("chart-5", ColorToken::Chart5),
        ("sidebar", ColorToken::Layer),
        ("sidebar-ring", ColorToken::Focus),
    ] {
        assert_eq!(resolve_shadcn_semantic_token(name), Some(expected));
    }

    // 五大设计系统预置差异化（编译同一 `btn-primary` 快捷类得到不同品牌主色）。
    let state = StyleState::default();
    let ep_btn =
        UtilityCompiler::for_system(DesignSystem::ElementPlus).evaluate("btn-primary", &state);
    let naive_btn =
        UtilityCompiler::for_system(DesignSystem::NaiveUi).evaluate("btn-primary", &state);
    let shadcn_btn =
        UtilityCompiler::for_system(DesignSystem::Shadcn).evaluate("btn-primary", &state);
    assert_ne!(ep_btn.background(), naive_btn.background());
    assert_ne!(shadcn_btn.background(), ep_btn.background());

    // rotate-* 解析与包围盒扩展。
    let compiler = UtilityCompiler::for_system(DesignSystem::Shadcn);
    let resolved = compiler.evaluate("rotate-45 bg-chart-1 text-sidebar-foreground", &state);
    assert!(resolved.background().is_some());
    assert!(resolved.foreground().is_some());
    let mut tf = TransformSpec::default();
    tf.apply_op(TransformOp::Rotate { degrees: 45.0 });
    assert!((tf.rotate_deg() - 45.0).abs() < 1e-4);
    let bounds = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("bounds")?;
    let mapped = tf.map_rect(bounds, bounds).ok_or("mapped")?;
    assert!(mapped.size()[0] > 140.0);

    // StyleEngine 支持 rgb()/!important/var(--x, fallback)。
    let engine = StyleEngine::parse(
        ".hero { color: rgb(255, 0, 128) !important; background-color: var(--missing, #112233); }",
    )?;
    let st = engine.resolve_for("div", &["hero"], false, false, false);
    assert_eq!(st.color(), Some(Color::rgb(255, 0, 128)));
    assert_eq!(st.background(), Some(Color::rgb(0x11, 0x22, 0x33)));
    Ok(())
}

#[test]
fn theme_import_parses_oklch_hsl_var_fallback_and_produces_theme_pair()
-> Result<(), Box<dyn std::error::Error>> {
    let json = r##"{
        "cssVars": {
            "light": {
                "primary": "oklch(0.62 0.21 255)",
                "background": "hsl(0 0% 100%)",
                "foreground": "222.2 84% 4.9%",
                "destructive": "var(--undefined-token, #ef4444)"
            },
            "dark": {
                "primary": "oklch(0.75 0.16 255)",
                "background": "#09090b"
            }
        }
    }"##;
    let imported = import_shadcn_theme(json)?;
    assert!(imported.color("primary").is_some());
    assert!(imported.color("background").is_some());
    assert!(imported.color("foreground").is_some());
    assert_eq!(
        imported.color("destructive").map(|c| c.light()),
        Some([0xef, 0x44, 0x44, 0xff])
    );

    let (light, dark) = imported.into_theme_pair(Theme::LIGHT, Theme::DARK);
    assert_eq!(
        light.color(ColorToken::Danger),
        Color::rgb(0xef, 0x44, 0x44)
    );
    assert_eq!(dark.color(ColorToken::Canvas), Color::rgb(0x09, 0x09, 0x0b));
    Ok(())
}

#[cfg(feature = "i18n-fluent")]
#[test]
fn fluent_dir_loader_and_component_text_provider_drive_ui_config_and_rtl()
-> Result<(), Box<dyn std::error::Error>> {
    use std::path::Path;
    use std::sync::Arc;

    use apex::app::{FluentComponentTextProvider, FluentI18n, Translations};
    use apex::components::{Direction, UiConfig};

    let locales_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let mut translations = Translations::new();
    let count = translations
        .load_dir("components", &locales_dir)
        .map_err(|diags| format!("load_dir failed: {diags:?}"))?;
    assert!(count >= 6);

    let catalog = translations
        .build()
        .map_err(|diags| format!("build failed: {diags:?}"))?;
    let fluent = FluentI18n::new(catalog, &["he-IL"]);
    assert_eq!(fluent.direction(), Direction::Rtl);
    assert!(
        fluent
            .format_display("components", "save", None)
            .starts_with('\u{200F}')
    );

    let provider = Arc::new(FluentComponentTextProvider::new(
        fluent.clone(),
        "components",
    ));
    let cfg = UiConfig::default().with_text_provider(provider);
    assert_eq!(cfg.text_resolved("cancel"), "ביטול");

    assert!(fluent.set_locale(&["zh-CN"]));
    assert_eq!(fluent.direction(), Direction::Ltr);
    assert_eq!(cfg.text_resolved("cancel"), "取消");
    assert_eq!(cfg.text_resolved("show_password"), "显示密码");
    Ok(())
}
