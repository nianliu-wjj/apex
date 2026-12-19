//! A reactive user action drives both scene edits and headless presentation.

use std::cell::Cell;
use std::rc::Rc;

use anyhow::{Context, ensure};
use apex::runtime::{Color, Element, HeadlessWindow, PhysicalSize, Point, Reactive, ViewHost};

#[test]
fn pointer_action_updates_a_retained_view_without_idle_frames() -> anyhow::Result<()> {
    let size = PhysicalSize::new(200, 90);
    let mut window = HeadlessWindow::new(size, Color::rgb(245, 248, 250));
    let graph = Reactive::default();
    let count = graph.signal(0);
    let builds = Rc::new(Cell::new(0));
    let mut host = ViewHost::new(graph.clone(), {
        let (builds, count) = (Rc::clone(&builds), count.clone());
        move || {
            builds.set(builds.get() + 1);
            let value = count.get();
            let count = count.clone();
            Element::button(format!("Count: {value}"), move || count.update(|n| *n += 1))
                .background(
                    if value == 0 {
                        Color::rgb(10, 40, 150)
                    } else {
                        Color::rgb(10, 110, 55)
                    }
                    .into(),
                )
        }
    });
    let sync = |host: &mut ViewHost, window: &mut HeadlessWindow| {
        window.update_scene(|scene| host.sync(scene, size, 1.0))
    };
    sync(&mut host, &mut window)?;
    ensure!(window.render()?, "the first frame was not presented");
    let initial = window.pixels().to_vec();
    let point = Point::new(8.0, 8.0);
    let ui = host.ui().context("no view")?;
    let button = ui.hit_test(point).context("button was not hit")?;
    assert_eq!(ui.label(button), Some("Count: 0"));
    assert!(ui.activate(button));
    sync(&mut host, &mut window)?;
    ensure!(window.render()?, "the input did not schedule a frame");
    let ui = host.ui().context("view disappeared after updating")?;
    assert_eq!(ui.hit_test(point), Some(button));
    assert_eq!(ui.label(button), Some("Count: 1"));
    assert_ne!(window.pixels(), initial);
    count.set(1);
    sync(&mut host, &mut window)?;
    assert!(!window.render()?);
    assert_eq!(*host.last_sync_timing().layout(), std::time::Duration::ZERO);
    assert_eq!(*host.last_sync_timing().paint(), std::time::Duration::ZERO);
    assert_eq!(builds.get(), 2);
    window.update_scene(|scene| host.unmount(scene))?;
    count.set(7);
    assert_eq!(*graph.flush(16).ran(), 0);
    Ok(())
}

#[test]
fn budgeted_sync_continues_deferred_effects_on_subsequent_frame() -> anyhow::Result<()> {
    use std::time::Duration;

    let size = PhysicalSize::new(200, 90);
    let mut window = HeadlessWindow::new(size, Color::rgb(245, 248, 250));
    let graph = Reactive::default();
    let owner = apex::reactive::Owner::default();
    let ran = Rc::new(Cell::new(0usize));
    let label_sig = graph.signal(String::from("init"));

    // 注册 4 个低优先级后台 Effect，配合 1 个 ViewHost 根视图构建 Effect。
    for idx in 0..4 {
        let ran = Rc::clone(&ran);
        let label_sig = label_sig.clone();
        graph.effect_at(&owner, apex::reactive::EffectPriority::Idle, move || {
            ran.set(ran.get() + 1);
            if idx == 3 {
                label_sig.set(String::from("settled"));
            }
        });
    }

    let mut host = ViewHost::new(graph, move || Element::text(label_sig.get()));

    // 第一帧仅给 2 个回调预算：根视图构建 + 1 个后台回调运行，仍有剩余工作等待续跑。
    let has_more = window
        .update_scene(|scene| host.sync_budgeted(scene, size, 1.0, 2, Duration::from_secs(1)))?;
    assert!(has_more);
    assert!(host.has_pending_work());
    assert!(ran.get() < 4);

    // 下一帧继续以充足预算完成全部续跑，并收敛为空闲状态。
    let has_more_after = window
        .update_scene(|scene| host.sync_budgeted(scene, size, 1.0, 64, Duration::from_secs(1)))?;
    assert!(!has_more_after);
    assert!(!host.has_pending_work());
    assert_eq!(ran.get(), 4);
    let ui = host.ui().context("view should be mounted")?;
    let root = ui.view().context("root element")?;
    assert_eq!(ui.label(root), Some("settled"));
    Ok(())
}
