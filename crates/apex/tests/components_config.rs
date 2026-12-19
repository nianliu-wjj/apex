//! Every scoped configuration override and token accessor.

use apex::components::{ConfigOverrides, Density, DesignTokens, Direction, Theme, UiConfig};

#[test]
fn every_override_changes_once_and_preserves_parent() {
    let parent = UiConfig::default();
    let overrides = ConfigOverrides::new()
        .theme(Theme::DARK)
        .tokens(DesignTokens::DARK)
        .locale("zh-CN")
        .direction(Direction::Rtl)
        .density(Density::Spacious)
        .z_index_base(42)
        .reduced_motion(true)
        .reduced_transparency(true);
    let child = UiConfig::merge(&parent, &overrides);
    assert_eq!(parent, UiConfig::new());
    assert_eq!(child.theme(), Theme::DARK);
    assert_eq!(child.tokens(), DesignTokens::DARK);
    assert_eq!(child.locale(), "zh-CN");
    assert_eq!(child.direction(), Direction::Rtl);
    assert_eq!(child.density(), Density::Spacious);
    assert_eq!(child.z_index_base(), 42);
    assert!(child.reduced_motion() && child.reduced_transparency());
    assert_eq!(child.version(), parent.version() + 1);
    assert_eq!(UiConfig::merge(&child, &overrides), child);
    assert_eq!(UiConfig::merge(&child, &ConfigOverrides::default()), child);
}

#[test]
fn design_tokens_scale_spacing_and_expose_semantic_values() {
    assert_eq!(DesignTokens::default(), DesignTokens::LIGHT);
    for (density, expected) in [
        (Density::Compact, 6.0),
        (Density::Comfortable, 8.0),
        (Density::Spacious, 10.0),
    ] {
        assert_eq!(DesignTokens::LIGHT.spacing(1.0, density), expected);
        assert_eq!(DesignTokens::LIGHT.spacing(-1.0, density), 0.0);
    }
    for tokens in [DesignTokens::LIGHT, DesignTokens::DARK] {
        assert!(tokens.radius_sm() < tokens.radius_md() && tokens.radius_md() < tokens.radius_lg());
        assert!(
            tokens.font_size_sm() < tokens.font_size_md()
                && tokens.font_size_md() < tokens.font_size_lg()
        );
        assert_ne!(tokens.success(), tokens.warning());
        assert_ne!(tokens.danger(), tokens.info());
    }
}
