//! CSS `transition-*` 的端到端行为：类名切换后颜色在若干帧内平滑过渡。

use std::time::{Duration, Instant};

use apex::components::{Element, Ui};
use apex::core::PhysicalSize;
use apex::text::TextSystem;

fn mount(classes: &str) -> Result<(apex::scene::Scene, Ui), Box<dyn std::error::Error>> {
    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(
        &mut scene,
        Element::row([])
            .width(40.0)
            .height(40.0)
            .classes(classes)
            .key("box"),
    )?;
    Ok((scene, ui))
}

#[test]
fn transition_utility_records_a_spec() -> Result<(), Box<dyn std::error::Error>> {
    let (mut scene, mut ui) = mount("bg-red-500 transition-colors duration-100")?;
    ui.sync(&mut scene, PhysicalSize::new(100, 100), 1.0)?;
    // 装好后应该有过渡状态机在推进（或已吸附）。
    let box_id = ui.find_by_key("box").ok_or("box")?;
    let sample = ui.transition_sample(box_id);
    assert!(
        sample.is_some(),
        "a node with transition-colors must expose a per-frame sample"
    );
    Ok(())
}

#[test]
fn changing_the_target_produces_an_intermediate_value() -> Result<(), Box<dyn std::error::Error>> {
    let (mut scene, mut ui) = mount("bg-red-500 transition-colors duration-200")?;
    let t0 = Instant::now();
    ui.sync_at(&mut scene, PhysicalSize::new(100, 100), 1.0, t0)?;
    let box_id = ui.find_by_key("box").ok_or("box")?;
    let red = ui
        .transition_sample(box_id)
        .ok_or("start sample")?
        .background()
        .ok_or("start background")?;

    // 换到蓝色。切换**当帧**采样仍等于起点（elapsed = 0），这是正确行为。
    ui.set_view(
        &mut scene,
        Element::row([])
            .width(40.0)
            .height(40.0)
            .classes("bg-blue-500 transition-colors duration-200")
            .key("box"),
    )?;
    let t1 = t0 + Duration::from_millis(16);
    ui.sync_at(&mut scene, PhysicalSize::new(100, 100), 1.0, t1)?;
    let at_switch = ui
        .transition_sample(box_id)
        .ok_or("switch sample")?
        .background()
        .ok_or("switch background")?;
    assert_eq!(
        at_switch, red,
        "the switch frame still shows the start colour"
    );

    // 过渡中途：既不等于红也不等于蓝。
    ui.sync_at(
        &mut scene,
        PhysicalSize::new(100, 100),
        1.0,
        t1 + Duration::from_millis(100),
    )?;
    let mid = ui
        .transition_sample(box_id)
        .ok_or("mid sample")?
        .background()
        .ok_or("mid background")?;
    assert_ne!(mid, red, "mid-transition colour must differ from the start");

    // 结束后吸附到目标色。
    ui.sync_at(
        &mut scene,
        PhysicalSize::new(100, 100),
        1.0,
        t1 + Duration::from_millis(400),
    )?;
    let end = ui
        .transition_sample(box_id)
        .ok_or("end sample")?
        .background()
        .ok_or("end background")?;
    assert_ne!(mid, end, "mid-transition colour must differ from the end");
    assert_ne!(end, red, "the settled colour is the new target");
    Ok(())
}

#[test]
fn transition_requests_a_follow_up_frame_while_running() -> Result<(), Box<dyn std::error::Error>> {
    let (mut scene, mut ui) = mount("bg-red-500 transition-colors duration-1000")?;
    let t0 = Instant::now();
    ui.sync_at(&mut scene, PhysicalSize::new(100, 100), 1.0, t0)?;

    // 初次同步只是初始化，不产生过渡；切换目标后才开始。
    ui.set_view(
        &mut scene,
        Element::row([])
            .width(40.0)
            .height(40.0)
            .classes("bg-blue-500 transition-colors duration-1000")
            .key("box"),
    )?;
    let t1 = t0 + Duration::from_millis(16);
    ui.sync_at(&mut scene, PhysicalSize::new(100, 100), 1.0, t1)?;
    let deadline = ui.animation_deadline();
    assert!(
        deadline.is_some_and(|deadline| deadline > t1),
        "a running transition must schedule the next sample, got {deadline:?}"
    );
    Ok(())
}
