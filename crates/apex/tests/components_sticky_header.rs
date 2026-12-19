//! `sticky_top` 在真实滚动容器中的端到端行为。

use apex::components::{Element, Ui};
use apex::core::PhysicalSize;
use apex::text::TextSystem;

/// 构造一个高 100、内含 40 个 40px 行的滚动列，首行带 `sticky_top(0)`。
fn build() -> Result<(apex::scene::Scene, Ui), Box<dyn std::error::Error>> {
    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let rows: Vec<Element> = (0..40)
        .map(|index| Element::text(format!("row {index}")).key(format!("r{index}")))
        .collect();
    ui.set_view(
        &mut scene,
        Element::scroll([Element::column(rows).key("content").padding(0.0)])
            .key("viewport")
            .height(100.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;
    Ok((scene, ui))
}

#[test]
fn sticky_element_keeps_its_axis_after_mount() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let rows: Vec<Element> = (0..10)
        .map(|index| Element::text(format!("row {index}")).key(format!("r{index}")))
        .collect();
    ui.set_view(
        &mut scene,
        Element::scroll([
            Element::text("Header").key("header").sticky_top(0.0),
            Element::column(rows).key("content"),
        ])
        .key("viewport")
        .height(80.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 80), 1.0)?;

    let header = ui.find_by_key("header").ok_or("header")?;
    // inset 为 0 且未滚动时，元素顶与贴附线重合：不需要平移。
    assert!(
        ui.sticky_offset(header)
            .is_none_or(|offset| !offset.is_sticking()),
        "unscrolled sticky header must not be sticking"
    );
    Ok(())
}

#[test]
fn scrolling_past_the_sticky_line_pushes_the_header_down() -> Result<(), Box<dyn std::error::Error>>
{
    let mut scene = apex::scene::Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let rows: Vec<Element> = (0..40)
        .map(|index| Element::text(format!("row {index}")).key(format!("r{index}")))
        .collect();
    ui.set_view(
        &mut scene,
        Element::scroll([
            Element::text("Header").key("header").sticky_top(0.0),
            Element::column(rows).key("content"),
        ])
        .key("viewport")
        .height(100.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;

    let viewport = ui.find_by_key("viewport").ok_or("viewport")?;
    let header = ui.find_by_key("header").ok_or("header")?;

    // 未滚动：不平移。
    let before = ui.sticky_offset(header);
    assert!(
        before.is_none_or(|offset| !offset.is_sticking()),
        "unscrolled header must not stick"
    );

    // 滚动 60 后：表头被推回贴附线，平移量正好等于滚动量。
    assert!(ui.scroll_to(viewport, 60.0), "scroll must apply");
    ui.sync(&mut scene, PhysicalSize::new(200, 100), 1.0)?;
    let after = ui.sticky_offset(header).ok_or("sticky offset")?;
    assert!(after.is_sticking(), "header must stick after scrolling");
    assert!(
        (after.translation()[1] - 60.0).abs() < 1.0,
        "expected ~60px of counter-translation, got {:?}",
        after.translation()
    );

    // 视口本身不是 sticky。
    assert!(ui.sticky_offset(viewport).is_none());
    Ok(())
}

#[test]
fn non_sticky_nodes_report_no_offset() -> Result<(), Box<dyn std::error::Error>> {
    let (_scene, ui) = build()?;
    let row = ui.find_by_key("r3").ok_or("row")?;
    assert!(ui.sticky_offset(row).is_none());
    Ok(())
}
