//! Patterns/ArnavK-09_selfish-moose-79.html — Uiverse.io / ArnavK-09 (MIT).

use std::io::{BufWriter, Write};
use std::path::Path;

use anyhow::Context;
use apex_runtime::accesskit::{
    Node as AccessNode, NodeId as AccessId, Role, TreeId, TreeInfo, TreeUpdate,
};
use apex_runtime::{
    AccessibilityEvent, AppEvent, Backend, Color, Event, Fill, HeadlessWindow, Node, NodeId,
    PhysicalSize, Primitive, Quad, Rect, Scene, SceneError, UiError, WindowOptions, run_with,
};

const TITLE: &str = "Galaxy · selfish-moose-79";
const WHITE: Color = Color::rgb(255, 255, 255);
const CASES: [(u32, u32, f64); 6] = [
    (196, 86, 1.0),
    (212, 124, 1.25),
    (212, 124, 1.5),
    (188, 48, 1.5),
    (113, 91, 2.0),
    (87, 18, 2.0),
];

fn shade(row: u32, scale: f64) -> u8 {
    // CSS places the 1px hard stop at the bottom of each top-anchored 30px tile.
    let period = 30.0 * scale;
    let texels = period.ceil();
    let sample = (f64::from(row) + 0.5).rem_euclid(period) * texels / period - 0.5;
    let left = sample.floor();
    let white = |slot: f64| u32::from((slot.rem_euclid(texels) + 0.5) * 30.0 <= texels * 29.0);
    // Fractional-period filtering mixes across the wrapped tile seam in encoded sRGB.
    let fraction = ((sample - left) * 256.0).round() as u32;
    let weight = white(left) * (256 - fraction) + white(left + 1.0) * fraction;
    ((255 * weight + 127) >> 8) as u8
}

fn pattern(
    scene: &mut Scene,
    root: &mut Option<NodeId>,
    size: PhysicalSize,
    scale: f64,
) -> Result<(), SceneError> {
    if let Some(old) = root.take() {
        scene.remove(old)?;
    }
    if !size.is_drawable() {
        return Ok(());
    }
    let parent = scene.insert(None, Node::default())?;
    *root = Some(parent);
    let height = *size.height();
    let width = (f64::from(*size.width()) / scale) as f32;
    let mut start = 0;
    let mut gray = shade(0, scale);
    for row in 1..=height {
        let next = if row < height { shade(row, scale) } else { 255 };
        if next != gray {
            if gray != 255
                && let Some(bounds) = Rect::from_edges(
                    0.0,
                    (f64::from(start) / scale) as f32,
                    width,
                    (f64::from(row) / scale) as f32,
                )
            {
                let quad = Quad::new(bounds, Fill::Solid(Color::rgb(gray, gray, gray).into()));
                scene.insert(
                    Some(parent),
                    Node::default().with_draw(Some(Primitive::Quad(quad))),
                )?;
            }
            start = row;
            gray = next;
        }
    }
    Ok(())
}

fn semantics() -> TreeUpdate {
    let id = AccessId(0);
    let mut window = AccessNode::new(Role::Window);
    window.set_label(TITLE);
    TreeUpdate {
        nodes: vec![(id, window)],
        tree: Some(TreeInfo::new(id)),
        tree_id: TreeId::ROOT,
        focus: id,
    }
}

fn window(backend: Backend) -> anyhow::Result<()> {
    let mut last = None;
    let mut root = None;
    run_with(
        WindowOptions::new(TITLE, 212, 124).with_accessibility(),
        backend,
        WHITE,
        move |ctx, event| {
            match event {
                AppEvent::Ready
                | AppEvent::Window(Event::Resized(_) | Event::ScaleFactorChanged(_)) => {
                    let size = ctx.window().physical_size();
                    let scale = ctx.window().scale_factor();
                    if last != Some((size, scale)) {
                        ctx.update_scene(|scene| pattern(scene, &mut root, size, scale))
                            .map_err(UiError::from)?;
                        last = Some((size, scale));
                    }
                }
                AppEvent::Window(Event::Accessibility(
                    AccessibilityEvent::InitialTreeRequested,
                )) => {
                    ctx.publish_accessibility(semantics());
                }
                _ => {}
            }
            Ok(())
        },
    )
    .map(|_| ())
    .map_err(|error| anyhow::anyhow!("{error:#}"))
}

fn capture(output: &Path) -> anyhow::Result<()> {
    let mut window = HeadlessWindow::new(PhysicalSize::default(), WHITE);
    let mut root = None;
    for (width, height, scale) in CASES {
        let physical = |logical| (f64::from(logical) * scale).round() as u32;
        let size = PhysicalSize::new(physical(width), physical(height));
        window.resize(size);
        window.set_scale_factor(scale as f32)?;
        window.update_scene(|scene| pattern(scene, &mut root, size, scale))?;
        assert!(window.render()?);
        assert!(!window.render()?);
        let file = std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(output.join(format!("apex-{width}x{height}-{scale}.ppm")))?;
        let mut out = BufWriter::new(file);
        writeln!(out, "P6\n{} {}\n255", size.width(), size.height())?;
        for pixel in window.pixels() {
            out.write_all(&pixel.to_be_bytes()[1..])?;
        }
        out.flush()?;
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
        None => window(Backend::Software),
        Some("--gpu") => window(Backend::Gpu),
        Some("--capture") => capture(Path::new(&args.next().context("capture directory")?)),
        Some(command) => anyhow::bail!("unknown Galaxy pattern command: {command}"),
    }
}

#[test]
fn pattern_survives_resize_without_leaving_stale_rows() -> anyhow::Result<()> {
    let mut window = HeadlessWindow::new(PhysicalSize::default(), WHITE);
    let mut root = None;
    for (width, height, scale, nonwhite) in [
        (196, 86, 1.0, &[(29, 0), (59, 0)][..]),
        (
            265,
            155,
            1.25,
            &[
                (36, 130),
                (37, 127),
                (74, 2),
                (111, 130),
                (112, 127),
                (149, 2),
            ],
        ),
        (318, 186, 1.5, &[(44, 0), (89, 0), (134, 0), (179, 0)]),
        (282, 72, 1.5, &[(44, 0)]),
        (
            226,
            182,
            2.0,
            &[(58, 0), (59, 0), (118, 0), (119, 0), (178, 0), (179, 0)],
        ),
        (174, 36, 2.0, &[]),
    ] {
        let size = PhysicalSize::new(width, height);
        window.resize(size);
        window.set_scale_factor(scale as f32)?;
        window.update_scene(|scene| pattern(scene, &mut root, size, scale))?;
        assert!(window.render()?);
        for (y, row) in window.pixels().chunks_exact(width as usize).enumerate() {
            let gray = nonwhite
                .iter()
                .find(|&&(row, _)| row == y)
                .map_or(255, |&(_, color)| color);
            assert!(
                row.iter()
                    .all(|&pixel| pixel == Color::rgb(gray, gray, gray).rgb32()),
                "{width}x{height} at {scale}, row {y}"
            );
        }
        assert!(!window.render()?);
    }
    let tree = semantics();
    assert_eq!(tree.nodes.len(), 1);
    let (id, node) = &tree.nodes[0];
    assert_eq!(tree.focus, *id);
    assert_eq!(node.role(), Role::Window);
    assert!(node.children().is_empty());
    assert!(!node.supports_action(apex_runtime::accesskit::Action::Click));
    Ok(())
}
