//! V4 tests for the optional declarative authoring layer (`Property`, `Binding`, `PropertySlot`,
//! `ResourceDictionary`, `ControlTemplate`, `ContentPresenter`), `UiConfig` global knobs, and
//! interaction directives (`ClickOutside`, `RepeatClick`, `TrapFocus`, `Mousewheel`).

use std::rc::Rc;
use std::time::Duration;

use apex::components::{
    Binding, ClickOutsideDirective, ConfigOverrides, ControlTemplate, Element, MousewheelDirective,
    Property, PropertySlot, RepeatClickDirective, ResourceDictionary, ResourceValue, Role,
    TemplatePart, TrapFocusDirective, UiConfig, WidgetSize,
};
use apex::core::{Color, Point, Rect};
use apex::reactive::{Owner, Reactive, ValuePriority};
use apex::scene::{Node, Scene};

#[test]
fn authoring_property_priority_two_way_binding_resources_and_template()
-> Result<(), Box<dyn std::error::Error>> {
    let prop = Property::new("padding", 8.0_f32).inherits(true);
    let mut slot = PropertySlot::new(prop);
    assert_eq!(slot.effective(), 8.0);
    slot.set_inherited(Some(12.0));
    assert_eq!(slot.effective(), 12.0);
    let style_id = slot.set_at(ValuePriority::Style, 14.0, 1);
    assert_eq!(slot.effective(), 14.0);
    let local_id = slot.set_at(ValuePriority::Local, 20.0, 1);
    assert_eq!(slot.effective(), 20.0);
    let anim_id = slot.set_at(ValuePriority::Animation, 24.0, 1);
    assert_eq!(slot.effective(), 24.0);
    assert!(slot.remove_entry(anim_id));
    assert_eq!(slot.effective(), 20.0);
    assert!(slot.remove_entry(local_id));
    assert_eq!(slot.effective(), 14.0);
    assert!(slot.remove_entry(style_id));
    assert_eq!(slot.effective(), 12.0);

    // OneWay / TwoWay / Derived 绑定与 link_two_way 同步。
    let graph = Reactive::default();
    let owner = Owner::default();
    let source = graph.signal(String::from("Apex"));
    let mirror = graph.signal(String::from("Init"));
    let two_way = Binding::TwoWay(source.clone());
    assert!(two_way.is_two_way());
    let handle = two_way
        .bind_two_way(&graph, &owner, mirror.clone())
        .ok_or("expected two-way handle")?;
    let _ = graph.flush(16);
    assert_eq!(mirror.get(), "Apex");
    mirror.set(String::from("Updated"));
    let _ = graph.flush(16);
    assert_eq!(source.get(), "Updated");
    assert!(two_way.write(String::from("Direct")));
    assert_eq!(source.get(), "Direct");
    handle.disconnect();

    let one_way = Binding::OneWay(source.clone());
    assert!(!one_way.write(String::from("Blocked")));
    let derived = Binding::Derived(graph.computed(move || format!("Title: {}", source.get())));
    assert_eq!(derived.try_read()?, "Title: Direct");

    // ResourceDictionary 父子回退查询（O(1) 哈希表）。
    let mut root_res = ResourceDictionary::new();
    root_res.insert("brand", ResourceValue::Color(Color::rgb(0, 95, 184)));
    root_res.insert("pad", ResourceValue::Scalar(16.0));
    let mut child_res = ResourceDictionary::with_parent(Rc::new(root_res));
    child_res.insert("label", ResourceValue::Text(Rc::from("Card")));
    assert_eq!(child_res.color("brand"), Some(Color::rgb(0, 95, 184)));
    assert_eq!(child_res.scalar("pad"), Some(16.0));
    assert_eq!(child_res.text("label"), Some("Card"));

    // ControlTemplate 编译到与函数式 DSL 相同的 Element 树。
    let template = ControlTemplate::new(
        "panel-card",
        vec![TemplatePart::new("PART_ContentHost", Role::Group, true)],
        |res, presenter| {
            let pad = res.scalar("pad").unwrap_or(8.0);
            Element::column([presenter.with_padding(pad).into_element()])
        },
    );
    let _el = Element::bind_text(&one_way).with_template(&template, &child_res);
    assert_eq!(template.id(), "panel-card");
    assert_eq!(template.parts().len(), 1);
    Ok(())
}

#[test]
fn ui_config_global_knobs_and_four_directives_behave_deterministically()
-> Result<(), Box<dyn std::error::Error>> {
    let base = UiConfig::new();
    assert_eq!(base.namespace(), "apex");
    assert_eq!(base.size(), WidgetSize::Medium);
    assert_eq!(
        base.bem_class("button", Some("primary")),
        "apex-button--primary"
    );

    let overrides = ConfigOverrides::new()
        .namespace("el")
        .size(WidgetSize::Small)
        .date_locale("zh-CN")
        .z_index_base(3000)
        .bordered(false)
        .hljs_enabled(false)
        .katex_enabled(true)
        .preflight_enabled(false);
    let merged = UiConfig::merge(&base, &overrides);
    assert_eq!(merged.namespace(), "el");
    assert_eq!(merged.size(), WidgetSize::Small);
    assert_eq!(merged.date_locale(), "zh-CN");
    assert_eq!(merged.z_index_base(), 3000);
    assert!(!merged.bordered());
    assert!(!merged.hljs_enabled());
    assert!(!merged.preflight_enabled());
    assert_eq!(merged.bem_class("dialog", None), "el-dialog");
    assert!(merged.version() > base.version());

    // 1. ClickOutsideDirective
    let popup = Rect::from_xywh(100.0, 100.0, 200.0, 120.0).ok_or("popup rect")?;
    let trigger = Rect::from_xywh(100.0, 60.0, 80.0, 32.0).ok_or("trigger rect")?;
    let mut click_out = ClickOutsideDirective::new(popup).exclude(trigger);
    assert!(!click_out.should_dismiss(Point::new(150.0, 150.0)));
    assert!(!click_out.should_dismiss(Point::new(120.0, 70.0)));
    assert!(click_out.should_dismiss(Point::new(10.0, 10.0)));
    click_out.set_active(false);
    assert!(!click_out.should_dismiss(Point::new(10.0, 10.0)));

    // 2. RepeatClickDirective
    let mut repeat =
        RepeatClickDirective::new(Duration::from_millis(400), Duration::from_millis(80));
    assert_eq!(repeat.pointer_down(), 1);
    assert_eq!(repeat.tick(Duration::from_millis(200)), 0);
    assert_eq!(repeat.tick(Duration::from_millis(200)), 1);
    assert_eq!(repeat.tick(Duration::from_millis(160)), 2);
    repeat.pointer_up();
    assert!(!repeat.is_pressed());
    assert_eq!(repeat.tick(Duration::from_millis(500)), 0);

    // 3. TrapFocusDirective
    let mut scene = Scene::default();
    let opener = scene.insert(None, Node::default())?;
    let n1 = scene.insert(Some(opener), Node::default())?;
    let n2 = scene.insert(Some(opener), Node::default())?;
    let n3 = scene.insert(Some(opener), Node::default())?;
    let mut trap = TrapFocusDirective::new();
    let ring = vec![n1, n2, n3];
    assert_eq!(trap.activate(ring, Some(opener)), Some(n1));
    assert_eq!(trap.step_tab(false), Some(n2));
    assert_eq!(trap.step_tab(false), Some(n3));
    assert_eq!(trap.step_tab(false), Some(n1));
    assert_eq!(trap.step_tab(true), Some(n3));
    assert_eq!(trap.deactivate(), Some(opener));

    // 4. MousewheelDirective
    let wheel = MousewheelDirective::new().with_line_height(32.0);
    let norm = wheel.normalize(0.0, 2.0, true, false);
    assert_eq!(norm.dx(), 0.0);
    assert_eq!(norm.dy(), 64.0);
    let swapped = wheel.normalize(0.0, 2.0, true, true);
    assert_eq!(swapped.dx(), 64.0);
    assert_eq!(swapped.dy(), 0.0);
    Ok(())
}
