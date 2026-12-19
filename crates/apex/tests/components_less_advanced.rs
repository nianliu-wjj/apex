//! Less 4.9.1 高级特性回归测试：
//! `@import`（含 `(once)` 去重与循环导入报错）、参数化 Mixin 与默认参数、Guard `when` 条件、
//! `:extend()` 选择器扩展、HSL 颜色运算函数与数学/通道函数。

use apex::components::css::{LessCompiler, LessError};

#[test]
fn less_imports_mixins_guards_and_extends_compile_accurately()
-> Result<(), Box<dyn std::error::Error>> {
    let mut compiler = LessCompiler::new();
    compiler.register_import("tokens.less", "@brand: #336699;\n@gap: 8px;\n");
    compiler.register_import(
        "mixins.less",
        r#"
.pill(@bg, @pad: 6px) {
    background: @bg;
    padding: @pad;
}
.responsive(@w) when (@w >= 12px) and (not (@w = 14px)) {
    border-width: 2px;
}
.responsive(@w) when (@w < 12px) {
    border-width: 1px;
}
"#,
    );

    let source = r#"
@import "tokens.less";
@import (once) "tokens.less";
@import "mixins.less";

.base {
    display: flex;
}

.card:extend(.base) {
    .pill(@brand, 10px);
    .responsive(16px);
}

.chip {
    &:extend(.base);
    .pill(#ffffff);
    .responsive(8px);
}
"#;
    let out = compiler.compile("app.less", source)?;
    let css = out.css();
    assert!(css.contains(".base, .card, .chip {"), "css was:\n{css}");
    assert!(css.contains("background: #336699;"), "css was:\n{css}");
    assert!(css.contains("padding: 10px;"), "css was:\n{css}");
    assert!(css.contains("border-width: 2px;"), "css was:\n{css}");
    assert!(css.contains("padding: 6px;"), "css was:\n{css}");
    assert!(css.contains("border-width: 1px;"), "css was:\n{css}");
    Ok(())
}

#[test]
fn less_circular_import_is_rejected_cleanly() {
    let mut compiler = LessCompiler::new();
    compiler.register_import("a.less", "@import \"b.less\";\n");
    compiler.register_import("b.less", "@import \"a.less\";\n");
    let err = compiler.compile("main.less", "@import \"a.less\";\n");
    assert!(matches!(err, Err(LessError::Syntax { .. })));
}

#[test]
fn less_hsl_color_and_math_functions_evaluate_correctly() -> Result<(), Box<dyn std::error::Error>>
{
    let compiler = LessCompiler::new();
    let source = r#"
@primary: #804020;
@semi: fade(@primary, 50%);
.theme {
    light: lighten(#000000, 50%);
    dark: darken(#ffffff, 50%);
    gray: greyscale(#ff0000);
    spun: spin(#ff0000, 120deg);
    faded: @semi;
    more-opaque: fadein(@semi, 25%);
    less-opaque: fadeout(@semi, 25%);
    from-hsl: hsl(120, 100%, 50%);
    from-hsla: hsla(240, 100%, 50%, 0.5);
    ctr-dark: contrast(#ffffff, #111111, #eeeeee);
    ctr-light: contrast(#000000, #111111, #eeeeee);
    ch-r: red(@primary);
    ch-g: green(@primary);
    ch-b: blue(@primary);
    ch-a: alpha(@semi);
    m-round: round(1.678px, 1);
    m-ceil: ceil(2.1px);
    m-floor: floor(2.9px);
    m-abs: abs(-12px);
    m-pct: percentage(0.5);
    m-sqrt: sqrt(16px);
    m-pow: pow(2px, 3);
    m-min: min(12px, 4px, 9px);
    m-max: max(12px, 4px, 9px);
    m-mul: 4px * 3;
    m-div: 24px / 4;
}
"#;
    let out = compiler.compile("colors.less", source)?;
    let css = out.css();
    assert!(css.contains("light: #808080;"), "css:\n{css}");
    assert!(css.contains("dark: #808080;"), "css:\n{css}");
    assert!(css.contains("gray: #808080;"), "css:\n{css}");
    assert!(css.contains("spun: #00ff00;"), "css:\n{css}");
    assert!(
        css.contains("faded: rgba(128, 64, 32, 0.5);"),
        "css:\n{css}"
    );
    assert!(
        css.contains("more-opaque: rgba(128, 64, 32, 0.75);"),
        "css:\n{css}"
    );
    assert!(
        css.contains("less-opaque: rgba(128, 64, 32, 0.25);"),
        "css:\n{css}"
    );
    assert!(css.contains("from-hsl: #00ff00;"), "css:\n{css}");
    assert!(
        css.contains("from-hsla: rgba(0, 0, 255, 0.5);"),
        "css:\n{css}"
    );
    assert!(css.contains("ctr-dark: #111111;"), "css:\n{css}");
    assert!(css.contains("ctr-light: #eeeeee;"), "css:\n{css}");
    assert!(css.contains("ch-r: 128;"), "css:\n{css}");
    assert!(css.contains("ch-g: 64;"), "css:\n{css}");
    assert!(css.contains("ch-b: 32;"), "css:\n{css}");
    assert!(css.contains("ch-a: 0.50;"), "css:\n{css}");
    assert!(css.contains("m-round: 1.70px;"), "css:\n{css}");
    assert!(css.contains("m-ceil: 3px;"), "css:\n{css}");
    assert!(css.contains("m-floor: 2px;"), "css:\n{css}");
    assert!(css.contains("m-abs: 12px;"), "css:\n{css}");
    assert!(css.contains("m-pct: 50%;"), "css:\n{css}");
    assert!(css.contains("m-sqrt: 4px;"), "css:\n{css}");
    assert!(css.contains("m-pow: 8px;"), "css:\n{css}");
    assert!(css.contains("m-min: 4px;"), "css:\n{css}");
    assert!(css.contains("m-max: 12px;"), "css:\n{css}");
    assert!(css.contains("m-mul: 12px;"), "css:\n{css}");
    assert!(css.contains("m-div: 6px;"), "css:\n{css}");
    Ok(())
}
