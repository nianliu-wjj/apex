//! Math metrics saturation, nested fractions, scripts, and malformed-group fallback.

extern crate apex as apex_base;
use apex_base::markdown::{MathAtom, MathMetrics, layout_math};

#[test]
fn metric_limits_and_each_math_atom_layout() {
    assert_eq!(MathMetrics::for_font_size(1.0).font_size(), 8.0);
    assert_eq!(MathMetrics::for_font_size(1000.0).font_size(), 96.0);
    let metrics = MathMetrics::for_font_size(20.0);
    assert_eq!(metrics.axis_height(), 5.0);
    assert_eq!(metrics.rule_thickness(), 1.0);
    for expression in [
        "",
        "x",
        "x^2",
        "x^{2}",
        "x_2",
        "x_{2}",
        "\\frac{a}{b}",
        "\\frac{{a}}{b}",
        "\\frac{unterminated",
        "\\frac{x}",
    ] {
        let layout = layout_math(expression, metrics);
        assert!(layout.width() > 0.0);
        assert_eq!(layout.total_height(), layout.ascent() + layout.descent());
        assert_eq!(layout.atoms().len(), 1);
    }
    assert!(matches!(
        layout_math("\\frac{a}{b}", metrics).atoms()[0],
        MathAtom::Fraction { .. }
    ));
    assert!(matches!(
        layout_math("x^2", metrics).atoms()[0],
        MathAtom::Script {
            sup: Some(_),
            sub: None,
            ..
        }
    ));
    assert!(matches!(
        layout_math("x_2", metrics).atoms()[0],
        MathAtom::Script {
            sup: None,
            sub: Some(_),
            ..
        }
    ));
}
