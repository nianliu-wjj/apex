//! D3 综合验收测试：
//! 1. 68 键组件多语言 + `UiConfig::text` / `with_text`
//! 2. DataGrid GroupBy + Aggregate（Count/Sum/Avg/Min/Max）
//! 3. Upload FileChooser 无头注入接缝
//! 4. ChartView `HorizontalBar` 与 `HeatMap` 真正矢量上屏
//! 5. MindMap 9 种形状 SVG 导出与 `mindmap_view` 组件
//! 6. KaTeX 嵌套花括号与矩阵单元格 MathML 输出

use apex_canvas::{ChartSeries, MindMapDocument, MindNode, MindNodeShape};
use apex_components::widgets::catalog_v2::{ChosenFile, FileChooser, UploadModel};
use apex_components::widgets::{
    ChartKind, ChartViewModel, MindMapViewState, chart_view, mindmap_view,
};
use apex_components::{AggregateOp, ColorToken, ConfigOverrides, UiConfig, group_and_aggregate};
use apex_core::{PhysicalSize, Rgba};
use apex_markdown::render_katex_mathml;
use apex_scene::{Primitive, Scene};
use apex_text::TextSystem;

struct MockChooser(Option<Vec<ChosenFile>>);
impl FileChooser for MockChooser {
    fn pick_files(&mut self, _allowed: &[&str], _multiple: bool) -> Option<Vec<ChosenFile>> {
        self.0.take()
    }
}

#[test]
fn d3_locale_datagrid_upload_chart_mindmap_and_katex_all_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. 68 键组件多语言 + 宿主覆写
    let zh_cfg = UiConfig::merge(
        &UiConfig::default(),
        &ConfigOverrides::default().locale("zh-CN"),
    )
    .with_text("save", "立刻保存");
    assert_eq!(zh_cfg.text("save"), "立刻保存");
    assert_eq!(zh_cfg.text("show_password"), "显示密码");

    // 2. DataGrid 分组聚合
    let rows = [("ops", 10.0), ("ops", 30.0), ("ui", 50.0)];
    let sums = group_and_aggregate(&rows, |r| r.0.to_owned(), |r| r.1, AggregateOp::Sum);
    assert_eq!(sums.len(), 2);
    assert_eq!(sums[0].group_key, "ops");
    assert!((sums[0].aggregate_value - 40.0).abs() < 1e-6);

    // 3. Upload FileChooser 无头注入
    let mut upload = UploadModel::new(4, 1024);
    let mut chooser = MockChooser(Some(vec![ChosenFile {
        name: String::from("avatar.png"),
        bytes: 512,
    }]));
    assert_eq!(upload.choose_with(&mut chooser, &["png"], true)?, 1);
    assert_eq!(upload.files().len(), 1);

    // 4. ChartView HorizontalBar & HeatMap 矢量上屏
    let accent: Rgba = zh_cfg.theme().color(ColorToken::Action).into();
    let series = ChartSeries::new("Load", vec![12.0, 48.0, 30.0, 80.0], accent);
    for kind in [ChartKind::HorizontalBar, ChartKind::HeatMap] {
        let model = ChartViewModel::new("Perf", kind, vec![series.clone()], 200.0, 120.0);
        let mut scene = Scene::default();
        let mut ui = apex_components::Ui::new(&mut scene, TextSystem::without_system_fonts())?;
        ui.set_view(&mut scene, chart_view(&model, &zh_cfg))?;
        ui.sync(&mut scene, PhysicalSize::new(260, 180), 1.0)?;
        assert!(
            scene
                .paint_items()
                .iter()
                .any(|item| matches!(item.draw(), Primitive::Path(_))),
            "{kind:?} must emit drawable PathPrim"
        );
    }

    // 5. MindMap 9 形状 SVG 导出 + mindmap_view
    let mut root = MindNode::new(1, "Root").with_shape(MindNodeShape::Diamond);
    root.add_child(MindNode::new(2, "Branch").with_shape(MindNodeShape::Ellipse));
    let doc = MindMapDocument::new(root);
    let svg = doc.export_svg();
    assert!(svg.contains("<polygon"));
    assert!(svg.contains("<ellipse"));
    let _mm = mindmap_view(
        &doc,
        &MindMapViewState::default(),
        [300.0, 200.0],
        &zh_cfg,
        |_| {},
        || {},
        || {},
    );

    // 6. KaTeX 嵌套花括号与矩阵单元格 MathML
    let mml =
        render_katex_mathml(r"\begin{pmatrix} \frac{a}{b} & \alpha \\ 1 & \text{ok} \end{pmatrix}");
    assert!(mml.contains("<mtable>"));
    assert!(mml.contains("<mfrac>"));
    assert!(mml.contains("<mi>α</mi>"));
    assert!(mml.contains("<mtext>ok</mtext>"));
    Ok(())
}
