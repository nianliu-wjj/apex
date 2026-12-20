//! Tests for Domain 8 (`apex-inspector`): schema-versioned CI JSON report, 9-tab DevTools
//! workspace, TimeTravelMachine message replay, and full-tree accessibility focus-stop audit.

use apex::inspector::{
    A11yStopAuditInput, DevToolsTab, DevToolsWorkspace, InspectorReport, InspectorTreeNode,
    TimeTravelMachine, audit_accessibility_stops,
};

#[test]
fn inspector_schema_json_devtools_tabs_time_travel_and_a11y_audit_work() {
    // 1. Inspector::report() 输出带 schemaVersion 的可 CI 断言 JSON 控件树。
    let report = InspectorReport::new(
        "1.0",
        vec![InspectorTreeNode::new(
            1,
            "Button",
            "Submit",
            [0.0, 0.0, 100.0, 32.0],
        )],
    );
    let json = report.to_schema_json();
    assert!(json.contains("\"schemaVersion\":\"1.0\""));
    assert!(json.contains("\"role\":\"Button\""));
    assert!(json.contains("\"label\":\"Submit\""));

    // 2. 9 页 DevTools 工作区（Inspector/Layout/Events/Bindings/Resources/Performance/Automation/Tools/Repl）。
    assert_eq!(DevToolsTab::ALL.len(), 9);
    let mut ws = DevToolsWorkspace::new();
    ws.select_tab(DevToolsTab::Repl);
    assert_eq!(ws.active_tab(), DevToolsTab::Repl);
    ws.record_property_source("btn.submit", "background", "Theme::DARK");
    assert_eq!(
        ws.property_source("btn.submit", "background"),
        Some("Theme::DARK")
    );

    // 3. 时间旅行：录制消息流并精准重放到任意历史第 N 步。
    let mut tt = TimeTravelMachine::new(0_i32, |state: &mut i32, delta: &i32| *state += *delta);
    tt.dispatch(10);
    tt.dispatch(5);
    tt.dispatch(-3);
    assert_eq!(tt.replay_at(0), 0);
    assert_eq!(tt.replay_at(1), 10);
    assert_eq!(tt.replay_at(2), 15);
    assert_eq!(tt.replay_at(3), 12);

    // 4. 全量焦点停靠点无障碍审计：role/name 非空 + 焦点环对比度 >= 3.0。
    let passing = audit_accessibility_stops(&[
        A11yStopAuditInput::new("btn.ok", "Button", "OK", 4.6),
        A11yStopAuditInput::new("input.name", "TextField", "Name", 3.5),
    ]);
    assert_eq!(passing.failure_count(), 0);
    let failing = audit_accessibility_stops(&[A11yStopAuditInput::new("bad", "Button", "", 1.8)]);
    assert_eq!(failing.failure_count(), 2);
}
