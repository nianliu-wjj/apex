//! Wave 7 多系列调色板 ChartView、交互式 FindBar、真实题型 Questionnaire、矢量圆弧 ProgressRing、
//! 真实输入 MaskedInput 与 JALXAML 事件绑定表验收测试。

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use apex::canvas::ChartSeries;
use apex::components::widgets::{
    ChartKind, ChartViewModel, FindModel, MaskSpec, MaskedInputState, ProgressRing, QuestionKind,
    QuestionStep, QuestionnaireModel, chart_view, find_bar_view_interactive,
    masked_input_view_interactive, progress_ring_view, questionnaire_view_interactive,
};
use apex::components::{
    ColorToken, Element, PointerInput, ResourceDictionary, Theme, Ui, UiConfig, XamlEventBindings,
    compile_xaml_to_element_with_events, parse_jalxaml,
};
use apex::core::{PhysicalSize, Point, Rgba};
use apex::scene::{Primitive, Scene};
use apex::text::TextSystem;

#[test]
fn multi_series_chart_vector_progress_ring_questionnaire_and_xaml_events_work()
-> Result<(), Box<dyn std::error::Error>> {
    let cfg = UiConfig::default();
    let c1: Rgba = Theme::LIGHT.color(ColorToken::Chart1).into();
    let c2: Rgba = Theme::LIGHT.color(ColorToken::Chart2).into();

    // 1. 多系列折线图合并全部可见系列 + Pie 5 色调色板
    let multi = ChartViewModel::new(
        "Dual Series",
        ChartKind::Line,
        vec![
            ChartSeries::new("CPU", vec![20.0, 40.0, 60.0], c1),
            ChartSeries::new("MEM", vec![35.0, 50.0, 45.0], c2),
        ],
        240.0,
        120.0,
    );
    let scene_multi = multi.build_canvas_scene_with_palette([c1, c2, c1, c2, c1]);
    assert!(
        scene_multi.nodes().len() >= 2,
        "all visible chart series must be rendered"
    );

    let pie = ChartViewModel::new(
        "Breakdown",
        ChartKind::Pie,
        vec![ChartSeries::new("Share", vec![30.0, 50.0, 20.0], c1)],
        120.0,
        120.0,
    );

    // 2. 真实矢量圆弧 ProgressRing
    let ring = progress_ring_view(ProgressRing::with_all(Some(0.75), 48.0, 4.0, false), &cfg);

    // 3. 真实题型 Questionnaire（单选/文本/评分）
    let q = QuestionnaireModel::with_all(
        vec![
            QuestionStep::with_all(
                String::from("q1"),
                String::from("Pick backend"),
                QuestionKind::SingleChoice(vec![String::from("DX12"), String::from("Metal")]),
                true,
            ),
            QuestionStep::with_all(
                String::from("q2"),
                String::from("Rate speed"),
                QuestionKind::Rating { max_stars: 5 },
                false,
            ),
        ],
        0,
        BTreeMap::new(),
        false,
    );
    let q_el = questionnaire_view_interactive(&q, &cfg, |_, _| {}, || {});

    // 4. FindBar 与 MaskedInput 真实输入控件
    let find = FindModel::default().with_query("apex");
    let find_el = find_bar_view_interactive(
        &find,
        &cfg,
        |_| {},
        |_| {},
        || {},
        || {},
        || {},
        || {},
        || {},
    );
    let mask_state = MaskedInputState::new(MaskSpec::phone());
    let mask_el = masked_input_view_interactive("Phone", &mask_state, &cfg, |_| {});

    let root = Element::column([
        chart_view(&multi, &cfg),
        chart_view(&pie, &cfg),
        ring,
        q_el,
        find_el,
        mask_el,
    ])
    .width(640.0)
    .height(900.0);

    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, root)?;
    ui.sync(&mut scene, PhysicalSize::new(640, 900), 1.0)?;
    assert!(
        scene
            .paint_items()
            .iter()
            .any(|item| matches!(item.draw(), Primitive::Path(_))),
        "ProgressRing and ChartView must emit vector Path primitives"
    );

    // 5. JALXAML 事件绑定表真实点击回调触发
    let xaml = r#"<StackPanel><Button Content="Save" Click="OnSave" Width="120" Height="40"/></StackPanel>"#;
    let ast = parse_jalxaml(xaml)?;
    let clicked = Rc::new(Cell::new(0u32));
    let clicked_c = Rc::clone(&clicked);
    let bindings = XamlEventBindings::new().on_click("OnSave", move || {
        clicked_c.set(clicked_c.get() + 1);
    });
    let xaml_el = compile_xaml_to_element_with_events(
        &ast,
        &ResourceDictionary::default(),
        &BTreeMap::new(),
        &bindings,
    );
    let mut xscene = Scene::default();
    let mut xui = Ui::new(&mut xscene, TextSystem::without_system_fonts())?;
    xui.set_view(&mut xscene, xaml_el)?;
    xui.sync(&mut xscene, PhysicalSize::new(200, 100), 1.0)?;
    let pt = Point::new(20.0, 20.0);
    let _ = xui.pointer_input(PointerInput::Down { extend: false }, Some(pt))?;
    let _ = xui.pointer_input(PointerInput::Up, Some(pt))?;
    assert_eq!(clicked.get(), 1);
    Ok(())
}
