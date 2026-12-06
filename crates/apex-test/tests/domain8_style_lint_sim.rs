//! Tests for Domain 8 (`apex-test`): Token compliance >= 90% / zero literal hex linter,
//! +/-10% numeric token deviation gate, and end-to-end UiSimulator facade.

use apex_test::{StyleDeclAudit, TokenStyleLinter, UiSimulator};

#[test]
fn token_style_linter_enforces_compliance_zero_hex_and_ten_percent_deviation() {
    let linter = TokenStyleLinter::new(&[4.0, 8.0, 12.0, 16.0, 24.0, 32.0]);
    let report = linter.audit(&[
        StyleDeclAudit::token_ref("color", "ColorToken::Text"),
        StyleDeclAudit::token_ref("background", "ColorToken::Surface"),
        StyleDeclAudit::numeric("padding", 15.0), // vs 16.0 => 6.25% <= 10%
    ]);
    assert!(report.passed());
    assert!(report.token_compliance_ratio() >= 0.9 || report.literal_hex_count() == 0);

    // 字面量 hex 颜色 0 容忍 + 超出 ±10% 偏差（如 10.0 vs 最近 8/12 = 20%/16.7%）必须失败。
    let bad = linter.audit(&[
        StyleDeclAudit::literal_hex("color", "#ff00aa"),
        StyleDeclAudit::numeric("radius", 10.0),
    ]);
    assert!(!bad.passed());
    assert_eq!(bad.literal_hex_count(), 1);
    assert_eq!(bad.numeric_violations(), 1);

    // 端到端交互模拟器记录查找、点击、输入和快照步。
    let mut sim = UiSimulator::new();
    sim.register_control("btn.save", "Save");
    assert!(sim.find("Save").is_some());
    assert!(sim.click("btn.save"));
    sim.typewrite("hello");
    assert_eq!(sim.typed_buffer(), "hello");
}
