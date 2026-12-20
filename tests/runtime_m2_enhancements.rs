//! M2 enhancements: ErrorBoundary panic/error isolation, RTL direction inheritance,
//! extended Theme metrics & SystemPreferences, StyleTransition/FLIP/PresenceList, and
//! Scrollbar + keyboard scrolling for regular Scroll viewports.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::Context;
use apex::runtime::{
    Color, Direction, Easing, Element, FlipAnimator, HeadlessWindow, PhysicalSize, PresenceList,
    Reactive, Rect, Rgba, ScrollStep, StyleTransition, SystemPreferences, Theme, ThemeMetrics,
    UiError, ViewHost,
};

#[test]
fn error_boundary_isolates_component_error_and_panic_with_fallback() -> anyhow::Result<()> {
    let size = PhysicalSize::new(240, 120);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let graph = Reactive::default();
    let mode = graph.signal(0_u8);

    let mut host = ViewHost::new(graph, {
        let mode = mode.clone();
        move || {
            let current = mode.get();
            Element::column([
                Element::text("Header OK"),
                Element::error_boundary(
                    move |_cx| match current {
                        0 => Ok(Element::text("Healthy Child")),
                        1 => Err(UiError::HookOrder(0)),
                        _ => {
                            // 故意通过标准库 unwind 验证错误边界对组件 panic 的隔离能力。
                            std::panic::resume_unwind(Box::new("simulated widget panic"))
                        }
                    },
                    |failure| {
                        let kind = if failure.is_panic() { "PANIC" } else { "ERR" };
                        Element::text(format!("Fallback[{kind}]: {}", failure.message()))
                    },
                ),
            ])
        }
    });

    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    let boundary_id = {
        let ui = host.ui().context("mounted")?;
        let root = ui.view().context("root")?;
        let children = ui.children(root).context("children")?;
        assert_eq!(ui.label(children[0]), Some("Header OK"));
        let boundary = children[1];
        let boundary_children = ui.children(boundary).context("boundary child")?;
        assert_eq!(ui.label(boundary_children[0]), Some("Healthy Child"));
        boundary
    };

    // 触发返回 Err(UiError) -> 错误边界展示回退内容，不中断同步。
    mode.set(1);
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    {
        let ui = host.ui().context("mounted err")?;
        let boundary_children = ui.children(boundary_id).context("boundary err child")?;
        assert!(
            ui.label(boundary_children[0])
                .is_some_and(|text| text.starts_with("Fallback[ERR]:"))
        );
    }

    // 触发组件 panic -> 错误边界 catch_unwind 捕获，不拖垮整个窗口。
    mode.set(2);
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    {
        let ui = host.ui().context("mounted panic")?;
        let boundary_children = ui.children(boundary_id).context("boundary panic child")?;
        assert!(ui.label(boundary_children[0]).is_some_and(|text| {
            text.contains("Fallback[PANIC]") && text.contains("simulated widget panic")
        }));
    }
    Ok(())
}

#[test]
fn direction_inheritance_propagates_rtl_down_to_descendant_rows() -> anyhow::Result<()> {
    let size = PhysicalSize::new(240, 80);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let mut host = ViewHost::new(Reactive::default(), || {
        Element::column([Element::row([
            Element::text("First").width(60.0),
            Element::text("Second").width(60.0),
        ])])
        .width(200.0)
        .direction(Direction::Rtl)
    });

    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    let ui = host.ui().context("mounted")?;
    let root = ui.view().context("root")?;
    let row = ui.children(root).context("row")?[0];
    let items = ui.children(row).context("items")?;
    let first_x = ui.bounds(items[0]).context("first bounds")?.edges()[0];
    let second_x = ui.bounds(items[1]).context("second bounds")?.edges()[0];
    // 在继承自父节点的 RTL 方向下，第一个子节点应排在第二个子节点的右侧。
    assert!(
        first_x > second_x,
        "expected RTL order first_x ({first_x}) > second_x ({second_x})"
    );
    Ok(())
}

#[test]
fn theme_metrics_and_system_preferences_update_without_rebuilding_components() -> anyhow::Result<()>
{
    let size = PhysicalSize::new(200, 80);
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    let builds = Rc::new(Cell::new(0usize));
    let mut host = ViewHost::new(Reactive::default(), {
        let builds = Rc::clone(&builds);
        move || {
            builds.set(builds.get() + 1);
            Element::button("Themed", || {})
        }
    });

    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert_eq!(builds.get(), 1);

    let custom_metrics = ThemeMetrics::default()
        .with_font_size_md(18.0)
        .with_radius_md(10.0);
    let dark = Theme::DARK.with_metrics(custom_metrics);
    assert_eq!(dark.metrics().font_size_md(), 18.0);
    assert_eq!(dark.metrics().radius_md(), 10.0);

    let prefs = SystemPreferences::new(dark, true, true);
    let ui = host.ui_mut().context("mounted")?;
    assert!(ui.apply_system_preferences(prefs));
    assert!(ui.system_preferences().reduced_motion());
    assert!(ui.system_preferences().reduced_transparency());
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    // 系统主题和偏好切换不应重跑组件构建闭包。
    assert_eq!(builds.get(), 1);
    Ok(())
}

#[test]
fn style_transition_flip_animator_and_presence_list_settle_to_idle() -> anyhow::Result<()> {
    let start = Instant::now();
    // 1. 样式属性自动过渡（标量 + 颜色），减弱动效时立即收敛。
    let mut opacity = StyleTransition::new(0.0_f32, Duration::from_millis(200), Easing::Smooth);
    opacity.set_target(1.0, start, false);
    assert!(opacity.is_running());
    let mid = opacity.tick(start + Duration::from_millis(100));
    assert!((0.4..=0.6).contains(&mid), "unexpected mid opacity {mid}");
    let end = opacity.tick(start + Duration::from_millis(250));
    assert_eq!(end, 1.0);
    assert!(!opacity.is_running());

    // 颜色过渡验证
    let from_color: Rgba = Color::rgb(0, 0, 0).into();
    let to_color: Rgba = Color::rgb(200, 100, 50).into();
    let blended = StyleTransition::interpolate_rgba(from_color, to_color, 0.5);
    assert_eq!(*blended.color(), Color::rgb(100, 50, 25));

    // 2. FLIP 布局动画：记录旧矩形与新矩形并插值，完成后自动静止。
    let mut flip = FlipAnimator::default();
    let old_rect = Rect::from_xywh(0.0, 0.0, 80.0, 40.0).context("old rect")?;
    let new_rect = Rect::from_xywh(100.0, 20.0, 120.0, 40.0).context("new rect")?;
    flip.record_first(1, old_rect);
    flip.animate_to_last(
        1,
        new_rect,
        start,
        Duration::from_millis(200),
        Easing::Linear,
        false,
    );
    assert!(flip.is_running());
    let half = flip
        .sample(1, start + Duration::from_millis(100))
        .context("flip mid")?;
    assert!((half.edges()[0] - 50.0).abs() < 1.0);
    let settled = flip
        .sample(1, start + Duration::from_millis(250))
        .context("flip end")?;
    assert_eq!(settled, new_rect);
    assert!(!flip.is_running());

    // 3. 组件退出生命周期集成（PresenceList）：退出项动画期间保持挂载，结束后自动卸载。
    let mut list = PresenceList::new(Duration::from_millis(100));
    list.sync_keys(["a", "b"], start, false);
    assert_eq!(list.mounted_keys().len(), 2);
    list.sync_keys(["a"], start + Duration::from_millis(10), false);
    // 刚退出时 "b" 仍应保留在挂载列表中播放退场动画。
    assert_eq!(list.mounted_keys().len(), 2);
    assert!(list.is_running());
    list.tick(start + Duration::from_millis(150));
    assert_eq!(list.mounted_keys(), vec!["a"]);
    assert!(!list.is_running());
    Ok(())
}

#[test]
fn scroll_with_scrollbar_and_keyboard_scroll_renders_thumb_and_navigates() -> anyhow::Result<()> {
    let size = PhysicalSize::new(120, 60);
    let mut window = HeadlessWindow::new(size, Color::rgb(245, 248, 252));
    let mut host = ViewHost::new(Reactive::default(), || {
        Element::scroll([Element::column([
            Element::text("Row 1").height(30.0),
            Element::text("Row 2").height(30.0),
            Element::text("Row 3").height(30.0),
            Element::text("Row 4").height(30.0),
        ])
        .width(100.0)])
        .width(120.0)
        .height(60.0)
        .scrollbar(true)
        .keyboard_scroll(true)
    });

    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?);
    let ui = host.ui_mut().context("mounted")?;
    let scroll_id = ui.view().context("scroll root")?;

    // 验证普通 Scroll 启用了键盘聚焦与可视滚动条几何。
    assert!(ui.can_focus(scroll_id));
    assert!(ui.focus(Some(scroll_id)));
    let geom_before = ui
        .scrollbar_geometry(scroll_id)
        .context("expected visible scrollbar geometry")?;
    assert!(geom_before.thumb().size()[1] < geom_before.track().size()[1]);

    // 键盘向下滚动并同步，验证滚动条滑块向下移动。
    assert!(ui.scroll_step(scroll_id, ScrollStep::PageDown));
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    assert!(window.render()?);
    let ui = host.ui().context("mounted after scroll")?;
    let geom_after = ui
        .scrollbar_geometry(scroll_id)
        .context("expected scrollbar after scroll")?;
    assert!(geom_after.thumb().edges()[1] > geom_before.thumb().edges()[1]);
    Ok(())
}

#[test]
fn flip_projects_subtree_and_hits_without_relayout() -> anyhow::Result<()> {
    let size = PhysicalSize::new(240, 120);
    let graph = Reactive::default();
    let padding = graph.signal(0.0_f32);
    let mut host = ViewHost::new(graph, {
        let padding = padding.clone();
        move || {
            Element::column([Element::row([Element::button("Move", || {})
                .key("button")
                .width(40.0)])
            .key("group")])
            .padding(padding.get())
        }
    });
    let mut window = HeadlessWindow::new(size, Color::rgb(255, 255, 255));
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    let ui = host.ui().context("mounted tree")?;
    let group = ui.find_by_key("group").context("group")?;
    let button = ui.find_by_key("button").context("button")?;
    let mut flip = FlipAnimator::default();
    flip.record_first(1, ui.bounds(group).context("first bounds")?);
    padding.set(32.0);
    window.update_scene(|scene| host.sync(scene, size, 1.0))?;
    let ui = host.ui().context("mounted tree")?;
    let last = ui.bounds(group).context("last bounds")?;
    let button_last = ui.bounds(button).context("last button bounds")?;
    let layouts = *ui.stats().layouts();
    let start = Instant::now();
    let duration = Duration::from_millis(200);
    flip.animate_to_last(1, last, start, duration, Easing::Linear, false);
    for (time, remaining) in [(duration / 2, 16.0), (duration, 0.0)] {
        assert!(flip.apply_position(
            1,
            group,
            host.ui_mut().context("mounted tree")?,
            start + time
        ));
        window.update_scene(|scene| host.sync(scene, size, 1.0))?;
        let ui = host.ui().context("mounted tree")?;
        let [x, y, ..] = ui.bounds(button).context("moving button")?.edges();
        assert_eq!(x, button_last.edges()[0] - remaining);
        assert_eq!(
            ui.hit_test(apex::runtime::Point::new(
                f64::from(x) + 4.0,
                f64::from(y) + 4.0
            )),
            Some(button)
        );
        assert_eq!(*ui.stats().layouts(), layouts);
        assert_eq!(*ui.stats().last_geometry_nodes(), 2);
    }
    assert!(!flip.is_running());
    flip.animate_to_last(1, last, start, duration, Easing::Linear, true);
    assert!(!flip.apply_position(1, group, host.ui_mut().context("mounted tree")?, start));
    Ok(())
}
