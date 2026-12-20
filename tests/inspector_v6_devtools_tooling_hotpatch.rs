//! V6 tests for `IconBrowserModel` (200+ searchable icons), `ComponentPlaygroundCatalog`,
//! `HotPatchSession` (state-preserving atomic rollback), `RenderRecorder` parity, and
//! `DevToolsWorkspace` 9-tab + CI `InspectorReport` JSON schema.

use apex::components::{ColorToken, CoreWidgetKind, ThemePreset, WidgetStateKind};
use apex::inspector::{
    ComponentPlaygroundCatalog, DevToolsTab, DevToolsWorkspace, DrawCommandRecord, HotPatchSession,
    IconBrowserModel, InspectorReport, InspectorTreeNode, RenderRecorder, ViewPatch,
};

#[test]
fn icon_browser_playground_hot_patch_render_recorder_and_devtools_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. IconBrowser 200+ 图标索引、过滤、尺寸/着色与代码片段复制
    let mut browser = IconBrowserModel::from_builtin();
    assert!(browser.total_count() >= 200);
    browser.set_preview_size(24);
    browser.set_tint(ColorToken::Action);
    let all_first = browser
        .filtered()
        .first()
        .map(|i| i.name().to_owned())
        .ok_or("empty icon browser")?;
    let snippet = browser
        .copy_snippet(&all_first)
        .ok_or("missing icon snippet")?;
    assert!(snippet.contains("size(24.0)"));
    assert!(snippet.contains("ColorToken::Action"));
    browser.set_query("arrow");
    assert!(!browser.filtered().is_empty());

    // 2. ComponentPlayground 20 核心控件目录与实时属性代码导出
    let mut playground = ComponentPlaygroundCatalog::new();
    assert_eq!(playground.entries().len(), 20);
    playground.set_theme(ThemePreset::Dark);
    playground.set_state(WidgetStateKind::Pressed);
    playground.set_prop(CoreWidgetKind::Button, "label", "Deploy");
    let code = playground
        .export_snippet(CoreWidgetKind::Button)
        .ok_or("missing snippet")?;
    assert!(code.contains("Dark") && code.contains("Pressed") && code.contains("Deploy"));

    // 3. HotPatchSession 保留状态、原地热更新、异常批次原子回滚
    let mut hot = HotPatchSession::new();
    hot.set_state("counter", "42");
    let ver = hot.apply_batch(&[
        ViewPatch::SetStyle {
            target: String::from("btn-save"),
            property: String::from("padding"),
            value: String::from("12px"),
        },
        ViewPatch::SetLabel {
            target: String::from("btn-save"),
            label: String::from("Save All"),
        },
    ])?;
    assert_eq!(ver, 1);
    assert_eq!(hot.state("counter"), Some("42"));
    assert_eq!(hot.style("btn-save", "padding"), Some("12px"));
    assert_eq!(hot.label("btn-save"), Some("Save All"));

    let bad = hot.apply_batch(&[
        ViewPatch::SetLabel {
            target: String::from("btn-save"),
            label: String::from("Should Rollback"),
        },
        ViewPatch::SetStyle {
            target: String::from(""),
            property: String::from("color"),
            value: String::from("red"),
        },
    ]);
    assert!(bad.is_err());
    assert_eq!(hot.label("btn-save"), Some("Save All"));
    assert_eq!(hot.state("counter"), Some("42"));

    // 4. RenderRecorder UI 线程录制 / 渲染线程回放像素一致性摘要
    let mut rec = RenderRecorder::new();
    rec.record(DrawCommandRecord::new(
        1,
        "quad",
        [0.0, 0.0, 100.0, 40.0],
        0x2358_B2FF,
    ));
    rec.record(DrawCommandRecord::new(
        1,
        "text",
        [8.0, 10.0, 60.0, 16.0],
        0xFFFF_FFFF,
    ));
    let mut replayed = RenderRecorder::new();
    rec.replay(|cmd| replayed.record(cmd.clone()));
    assert_eq!(rec.digest(), replayed.digest());

    // 5. DevTools 9 页与 Inspector schema JSON
    assert_eq!(DevToolsTab::ALL.len(), 9);
    let mut ws = DevToolsWorkspace::new();
    ws.select_tab(DevToolsTab::Performance);
    assert_eq!(ws.active_tab(), DevToolsTab::Performance);
    let report = InspectorReport::new(
        "1.0",
        vec![InspectorTreeNode::new(
            1,
            "Button",
            "Save",
            [0.0, 0.0, 80.0, 32.0],
        )],
    );
    let json = report.to_schema_json();
    assert!(json.contains("\"schemaVersion\":\"1.0\""));
    assert!(json.contains("\"role\":\"Button\""));
    Ok(())
}
