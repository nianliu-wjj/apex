//! SVG 视图的端到端行为测试：解析 → 挂载 → 布局 → 场景图元。
//!
//! 单元测试只验证「轮廓几何与着色规则」；这里验证真正挂进保留树之后，
//! 场景里确实出现了可绘制的路径图元、缩放跟随布局、主题色进入图元。

use std::error::Error;

use apex::core::PhysicalSize;
use apex::scene::{Primitive, Scene};
use apex::text::TextSystem;

use crate::components::svg_view::{svg_view, svg_view_auto};
use crate::components::{ColorToken, Theme, Ui};

const FILLED: &str =
    r##"<svg viewBox="0 0 24 24"><path d="M4 4 L20 4 L20 20 L4 20 Z" fill="#ff0000"/></svg>"##;
const CURRENT_COLOR: &str =
    r##"<svg viewBox="0 0 24 24"><path d="M4 4 L20 4 L20 20 L4 20 Z" fill="currentColor"/></svg>"##;

fn paths(scene: &Scene) -> Vec<apex::scene::PathPrim> {
    scene
        .paint_items()
        .into_iter()
        .filter_map(|item| match item.draw() {
            Primitive::Path(path) => Some(path.clone()),
            _ => None,
        })
        .collect()
}

fn mount(
    view: crate::components::Element,
    size: PhysicalSize,
) -> Result<(Ui, Scene), Box<dyn Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, size, 1.0)?;
    Ok((ui, scene))
}

#[test]
fn mounted_view_emits_drawable_path_primitives() -> Result<(), Box<dyn Error>> {
    let (_ui, scene) = mount(
        svg_view(FILLED, 24.0, 24.0, ColorToken::Text),
        PhysicalSize::new(100, 100),
    )?;
    let prims = paths(&scene);
    assert_eq!(
        prims.len(),
        1,
        "one filled shape becomes one path primitive"
    );
    // 显式红色的形状不会被主题色覆盖。
    assert_eq!(
        *prims[0].fill().color(),
        apex::core::Color::rgb(255, 0, 0),
        "explicit fill survives theming"
    );
    Ok(())
}

#[test]
fn current_color_follows_the_subtree_theme() -> Result<(), Box<dyn Error>> {
    let view = svg_view(CURRENT_COLOR, 24.0, 24.0, ColorToken::Action).theme(Theme::DARK);
    let (_ui, scene) = mount(view, PhysicalSize::new(100, 100))?;
    let prims = paths(&scene);
    assert_eq!(prims.len(), 1);
    let expected = Theme::DARK.color(ColorToken::Action);
    assert_eq!(
        *prims[0].fill().color(),
        expected,
        "currentColor resolves through the subtree theme"
    );
    Ok(())
}

#[test]
fn layout_size_drives_the_scale_without_reparsing() -> Result<(), Box<dyn Error>> {
    // 48 高度的视图：轮廓应覆盖 32 逻辑像素（16 的 2 倍），并居中在 48 的盒子里。
    let view = svg_view(FILLED, 48.0, 48.0, ColorToken::Text);
    let (_ui, scene) = mount(view, PhysicalSize::new(200, 200))?;
    let prims = paths(&scene);
    assert_eq!(prims.len(), 1);
    let [left, top, right, bottom] = prims[0].bounds().edges();
    assert!(
        (right - left - 32.0).abs() < 0.5,
        "scaled width {}",
        right - left
    );
    assert!(
        (bottom - top - 32.0).abs() < 0.5,
        "scaled height {}",
        bottom - top
    );
    Ok(())
}

#[test]
fn auto_sized_view_keeps_the_source_aspect_ratio() -> Result<(), Box<dyn Error>> {
    // 48×24 文档、只给高度 24：宽应为 48。
    let wide = r##"<svg viewBox="0 0 48 24"><path d="M0 0 L48 0 L48 24 Z" fill="#000000"/></svg>"##;
    let view = svg_view_auto(wide, 24.0, ColorToken::Text);
    let (_ui, scene) = mount(view, PhysicalSize::new(200, 200))?;
    let prims = paths(&scene);
    assert_eq!(prims.len(), 1);
    let [left, _, right, _] = prims[0].bounds().edges();
    assert!((right - left - 48.0).abs() < 0.5, "width {}", right - left);
    Ok(())
}

#[test]
fn empty_source_mounts_without_emitting_paths() -> Result<(), Box<dyn Error>> {
    let (_ui, scene) = mount(
        svg_view("", 24.0, 24.0, ColorToken::Text),
        PhysicalSize::new(100, 100),
    )?;
    assert!(paths(&scene).is_empty(), "invalid source renders nothing");
    Ok(())
}

#[test]
fn remounting_with_the_same_source_keeps_the_primitive_count_stable() -> Result<(), Box<dyn Error>>
{
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::new())?;
    let size = PhysicalSize::new(100, 100);
    ui.set_view(
        &mut scene,
        svg_view(FILLED, 24.0, 24.0, ColorToken::Text).key("icon"),
    )?;
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(paths(&scene).len(), 1);

    // 同 key、同源码重建：节点被复用，图元不重复、不残留。
    ui.set_view(
        &mut scene,
        svg_view(FILLED, 24.0, 24.0, ColorToken::Text).key("icon"),
    )?;
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(
        paths(&scene).len(),
        1,
        "reconcile neither duplicates nor leaks ink"
    );
    Ok(())
}
