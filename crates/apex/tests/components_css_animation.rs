//! Animation shorthand, timing, direction, interpolation, and reduced motion.

use apex::components::css::{
    AnimationDirection, CssAnimationSpec, CssValue, KeyframeStop, KeyframesRule,
};
use apex::core::{Color, Rgba};
use std::collections::BTreeMap;

#[test]
fn shorthand_parses_duration_delay_iterations_and_ignored_timing_tokens()
-> Result<(), Box<dyn std::error::Error>> {
    let spec = CssAnimationSpec::parse_shorthand("pulse 2s 100ms 3 reverse ease-in forwards")
        .ok_or("spec")?;
    assert_eq!(spec.name(), "pulse");
    assert_eq!(*spec.duration_ms(), 2000.0);
    assert_eq!(*spec.delay_ms(), 100.0);
    assert_eq!(*spec.iteration_count(), 3.0);
    assert_eq!(*spec.direction(), AnimationDirection::Reverse);
    let infinite =
        CssAnimationSpec::parse_shorthand("pulse 1s infinite alternate").ok_or("spec")?;
    assert!(infinite.iteration_count().is_infinite());
    assert_eq!(*infinite.direction(), AnimationDirection::Alternate);
    assert!(CssAnimationSpec::parse_shorthand("").is_none());
    assert!(CssAnimationSpec::parse_shorthand("ease linear both").is_none());
    Ok(())
}

#[test]
fn keyframes_interpolate_all_value_types_and_honor_playback_modes() {
    let from = BTreeMap::from([
        ("width".into(), CssValue::Length(0.0)),
        ("opacity".into(), CssValue::Number(0.0)),
        (
            "color".into(),
            CssValue::Color(Rgba::new(Color::rgb(0, 0, 0), 0)),
        ),
        ("direction".into(), CssValue::Keyword("ltr".into())),
    ]);
    let to = BTreeMap::from([
        ("width".into(), CssValue::Length(100.0)),
        ("opacity".into(), CssValue::Number(1.0)),
        (
            "color".into(),
            CssValue::Color(Rgba::new(Color::rgb(100, 200, 50), 200)),
        ),
        ("direction".into(), CssValue::Keyword("rtl".into())),
        ("height".into(), CssValue::Length(20.0)),
    ]);
    let rule = KeyframesRule::new(
        "pulse",
        vec![
            KeyframeStop::with_all(1.0, to.clone()),
            KeyframeStop::with_all(0.0, from),
        ],
    );
    assert_eq!(*rule.stops()[0].offset(), 0.0);
    assert_eq!(rule.name(), "pulse");
    let spec =
        CssAnimationSpec::with_all("pulse".into(), 100.0, 10.0, 1.0, AnimationDirection::Normal);
    let mid = rule.sample(60.0, &spec, false);
    assert_eq!(mid.get("width"), Some(&CssValue::Length(50.0)));
    assert_eq!(mid.get("opacity"), Some(&CssValue::Number(0.5)));
    assert_eq!(
        mid.get("color"),
        Some(&CssValue::Color(Rgba::new(Color::rgb(50, 100, 25), 100)))
    );
    assert_eq!(mid.get("direction"), Some(&CssValue::Keyword("rtl".into())));
    assert_eq!(
        rule.sample(20.0, &spec, false).get("direction"),
        Some(&CssValue::Keyword("ltr".into()))
    );
    assert_eq!(rule.sample(1000.0, &spec, false), to);
    assert_eq!(rule.sample(0.0, &spec, true), to);
    assert_eq!(
        rule.sample(
            0.0,
            &CssAnimationSpec::with_all("pulse".into(), 0.0, 0.0, 1.0, AnimationDirection::Normal),
            false
        ),
        to
    );
    for (direction, time, expected) in [
        (AnimationDirection::Reverse, 25.0, 75.0),
        (AnimationDirection::Alternate, 125.0, 75.0),
        (AnimationDirection::Alternate, 225.0, 25.0),
    ] {
        let spec = CssAnimationSpec::with_all("pulse".into(), 100.0, 0.0, f32::INFINITY, direction);
        assert_eq!(
            rule.sample(time, &spec, false).get("width"),
            Some(&CssValue::Length(expected))
        );
    }
    assert!(
        KeyframesRule::new("empty", Vec::new())
            .sample(0.0, &spec, false)
            .is_empty()
    );
}
