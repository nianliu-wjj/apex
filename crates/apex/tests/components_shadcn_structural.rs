//! shadcn 结构组件的端到端行为：`ToggleGroup` 的点击切换与 `AspectRatio` 的实际布局。

use std::cell::RefCell;
use std::rc::Rc;

use apex::components::widgets::shadcn_structural::{
    ToggleGroupMode, ToggleItem, apply_toggle, aspect_ratio_view, toggle_group_view,
};
use apex::components::{Element, Ui, UiConfig};
use apex::core::PhysicalSize;
use apex::reactive::Reactive;
use apex::text::TextSystem;

#[test]
fn toggle_group_updates_the_signal_on_click() -> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let owner = apex::reactive::Owner::default();
    let selected = graph.signal_owned(&owner, Vec::<Rc<str>>::new());
    let changes = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&changes);
    let config = UiConfig::new();

    let view = toggle_group_view(
        [ToggleItem::new("bold", "B"), ToggleItem::new("italic", "I")],
        selected.clone(),
        ToggleGroupMode::Multiple,
        &config,
        move |next| sink.borrow_mut().push(next),
    );

    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(200, 60), 1.0)?;

    // 点击第一个按钮（"bold"）。
    let bold = ui.find_by_key("bold").ok_or("bold button")?;
    let bounds = ui.bounds(bold).ok_or("bold bounds")?;
    let [l, t, r, b] = bounds.edges();
    let center = apex::core::Point::new(f64::from((l + r) * 0.5), f64::from((t + b) * 0.5));
    ui.pointer_input(apex::components::PointerInput::Move, Some(center))?;
    ui.pointer_input(
        apex::components::PointerInput::Down { extend: false },
        Some(center),
    )?;
    ui.pointer_input(apex::components::PointerInput::Up, Some(center))?;

    // 回调被调用，且选中集合包含 bold。
    assert_eq!(changes.borrow().len(), 1, "one change per click");
    let next = changes.borrow()[0].clone();
    assert_eq!(next.len(), 1);
    assert_eq!(&*next[0], "bold");
    Ok(())
}

#[test]
fn aspect_ratio_view_lays_out_a_sixteen_by_nine_box() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    // 宽度 160 → 高度应为 90。
    // 列容器的交叉轴是水平方向：子元素被拉伸到父宽 160。
    let view =
        Element::column(
            [aspect_ratio_view(16.0 / 9.0, Element::row([]).key("media")).key("ratio")],
        )
        .width(160.0)
        .key("wrapper");
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(400, 400), 1.0)?;

    let wrapper = ui.find_by_key("ratio").ok_or("ratio")?;
    let bounds = ui.bounds(wrapper).ok_or("ratio bounds")?;
    let (width, height) = (bounds.size()[0], bounds.size()[1]);
    assert!(
        (width - 160.0).abs() < 1.0,
        "width should stay 160, got {width}"
    );
    assert!(
        (height - 90.0).abs() < 2.0,
        "16:9 of 160px is 90px, got {height}"
    );
    Ok(())
}

#[test]
fn apply_toggle_semantics_match_radix_defaults() {
    // 单选：点已选项保持选中。
    let single = vec![Rc::from("a")];
    assert_eq!(apply_toggle(ToggleGroupMode::Single, &single, "a").len(), 1);
    // 多选：点已选项取消。
    assert!(apply_toggle(ToggleGroupMode::Multiple, &single, "a").is_empty());
}
