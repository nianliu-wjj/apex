//! V3 tests for Markdown GFM 2.0 (Table, Image, TaskList, Footnote, SanitizedHtml) and
//! Math 2.0 (8 math styles, Radical/Matrix/LargeOperator/Delimiter atoms, MathML+HTML dual track).

extern crate apex as apex_base;
use apex_base::markdown::{
    GfmAlign, GfmBlock, MathAtomV2, MathStyleV2, parse_gfm_blocks, parse_math_v2,
    render_math_html_and_mathml,
};

#[test]
fn gfm_2_0_parses_tables_images_tasks_footnotes_and_sanitized_html() {
    let md = "\
| Name | Score |
| :--- | ---: |
| Apex | 100 |

![Logo](https://apex.dev/logo.png \"Apex\")

- [x] Done task
- [ ] Open task

[^1]: Footnote detail

<div>safe</div><script>evil()</script>
";
    let blocks = parse_gfm_blocks(md);
    assert!(blocks.iter().any(|b| matches!(
        b,
        GfmBlock::Table { header, rows, align }
        if header.len() == 2 && rows.len() == 1 && align == &[GfmAlign::Left, GfmAlign::Right]
    )));
    assert!(blocks.iter().any(|b| matches!(
        b,
        GfmBlock::Image { alt, url, .. } if alt == "Logo" && url == "https://apex.dev/logo.png"
    )));
    assert!(blocks.iter().any(|b| matches!(
        b,
        GfmBlock::TaskList { items } if items.len() == 2 && items[0].0 && !items[1].0
    )));
    assert!(blocks.iter().any(|b| matches!(
        b,
        GfmBlock::Footnote { label, .. } if label == "1"
    )));
    assert!(blocks.iter().any(|b| matches!(
        b,
        GfmBlock::SanitizedHtml(html) if html.contains("<div>safe</div>") && !html.contains("script")
    )));
}

#[test]
fn math_2_0_handles_radicals_matrices_operators_styles_and_dual_mathml_html() {
    assert_eq!(MathStyleV2::ALL.len(), 8);
    let atoms = parse_math_v2(
        "\\sqrt{x^2 + 1} + \\sum_{i=1}^{n} \\begin{matrix} a & b \\\\ c & d \\end{matrix}",
    );
    assert!(atoms.iter().any(|a| matches!(a, MathAtomV2::Radical(_))));
    assert!(
        atoms
            .iter()
            .any(|a| matches!(a, MathAtomV2::LargeOperator(_)))
    );
    assert!(
        atoms
            .iter()
            .any(|a| matches!(a, MathAtomV2::Matrix { rows, .. } if *rows == 2))
    );

    let dual = render_math_html_and_mathml("\\sqrt{x} + \\frac{1}{2}");
    assert!(dual.html().contains("apex-math"));
    assert!(dual.mathml().contains("<math"));
    assert!(dual.mathml().contains("<msqrt>"));
    assert!(dual.mathml().contains("<mfrac>"));
}
