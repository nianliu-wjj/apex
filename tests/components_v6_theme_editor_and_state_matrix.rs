//! V6 tests for `ThemeDocument` (OKLab/OKLCH seed derivation, WCAG contrast validation,
//! CSS vars / Rust snippet / JSON round-trip) and `StateMatrixAudit` (core widgets × states × presets).

use apex::components::{
    ColorToken, CoreWidgetKind, StateMatrixAudit, ThemeDocument, ThemePreset, Ui, WidgetStateKind,
};
use apex::core::{Color, PhysicalSize};
use apex::scene::Scene;
use apex::text::TextSystem;

#[test]
fn theme_document_derives_seed_validates_wcag_and_roundtrips_css_rust_json()
-> Result<(), Box<dyn std::error::Error>> {
    let seed = Color::rgb(0, 95, 184);
    let light_doc = ThemeDocument::derive_from_seed("Ocean Light", seed, false);
    assert!(
        light_doc.validate_contrast().is_empty(),
        "light seed theme contrast issues: {:?}",
        light_doc.validate_contrast()
    );

    let dark_doc = ThemeDocument::derive_from_seed("Ocean Dark", seed, true);
    assert!(
        dark_doc.validate_contrast().is_empty(),
        "dark seed theme contrast issues: {:?}",
        dark_doc.validate_contrast()
    );

    let hc_doc = ThemeDocument::derive_high_contrast("Ocean HC", seed);
    assert!(
        hc_doc.validate_contrast().is_empty(),
        "high-contrast theme contrast issues: {:?}",
        hc_doc.validate_contrast()
    );

    // 导出 CSS 与 resolve_theme() 完全同源。
    let theme = light_doc.resolve_theme();
    let css = light_doc.to_css_vars();
    let action = theme.color(ColorToken::Action);
    let expected_hex = format!(
        "--apex-color-action: #{:02x}{:02x}{:02x};",
        action.red(),
        action.green(),
        action.blue()
    );
    assert!(css.contains(&expected_hex));

    let rust_code = light_doc.to_rust_snippet("ocean_light");
    assert!(rust_code.contains("pub const fn ocean_light() -> Theme"));
    assert!(rust_code.contains("ColorToken::Action"));

    // JSON 无损往返。
    let json = light_doc.to_json();
    let restored = ThemeDocument::from_json(&json)?;
    assert_eq!(restored.name(), "Ocean Light");
    assert_eq!(restored.resolve_theme(), theme);

    // 人为制造低对比度覆盖时，validate_contrast 必须检出违例。
    let mut broken = light_doc;
    let surface = theme.color(ColorToken::Surface);
    broken.set_override(ColorToken::Text, surface);
    assert!(!broken.validate_contrast().is_empty());
    Ok(())
}

#[test]
fn state_matrix_audit_covers_all_20_widgets_7_states_and_presets()
-> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(CoreWidgetKind::ALL.len(), 20);
    assert_eq!(WidgetStateKind::ALL.len(), 7);
    assert_eq!(ThemePreset::ALL.len(), 5);

    let audit = StateMatrixAudit::generate();
    assert_eq!(audit.cells().len(), 700);
    assert_eq!(audit.missing_states(), 0);
    assert!(audit.is_complete());

    // Mount one structural preview per preset; these are not component golden images.
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    for sample_idx in (0..audit.cells().len()).step_by(20 * 7) {
        let cell = audit.cells()[sample_idx];
        ui.set_view(&mut scene, cell.render_element())?;
        ui.sync(&mut scene, PhysicalSize::new(220, 60), 1.0)?;
        assert!(!scene.paint_items().is_empty());
    }
    Ok(())
}
