//! Inert viewport patterns from Galaxy (MIT), by ArnavK-09, 16alves02 and Juanes200122 / Uiverse.io.

use std::io::{BufWriter, Write};
use std::path::Path;

use anyhow::Context;
use apex_runtime::accesskit::{
    Node as AccessNode, NodeId as AccessId, Role, TreeId, TreeInfo, TreeUpdate,
};
use apex_runtime::{
    AccessibilityEvent, AppEvent, Backend, Bitmap, BitmapFormat, Color, Event, Fill,
    HeadlessWindow, ImageQuad, Node, NodeId, PhysicalSize, Primitive, Quad, Rect, Scene,
    SceneError, UiError, WindowOptions, run_with,
};

const WHITE: Color = Color::rgb(255, 255, 255);
const CASES: [(u32, u32, f64); 6] = [
    (196, 86, 1.0),
    (212, 124, 1.25),
    (212, 124, 1.5),
    (188, 48, 1.5),
    (113, 91, 2.0),
    (87, 18, 2.0),
];

#[derive(Clone, Copy)]
enum Sample {
    Moose,
    Cougar,
    Swan,
}

impl Sample {
    fn title(self) -> &'static str {
        match self {
            Self::Moose => "Galaxy · selfish-moose-79",
            Self::Cougar => "Galaxy · tender-cougar-31",
            Self::Swan => "Galaxy · foolish-swan-57",
        }
    }

    fn paint(self, coordinate: u32, scale: f64) -> Color {
        let period = match self {
            Self::Moose => 30.0,
            Self::Cougar => 120.0,
            Self::Swan => unreachable!("diagonal tile is not a stripe"),
        } * scale;
        let texels = period.ceil();
        let position = (f64::from(coordinate) + 0.5).rem_euclid(period) * texels / period - 0.5;
        let left = position.floor();
        let texel = |slot: f64| {
            let t = (slot.rem_euclid(texels) + 0.5) / texels;
            match self {
                Self::Moose if t <= 29.0 / 30.0 => [255; 3],
                Self::Moose => [0; 3],
                Self::Cougar if t < 0.30 => [40, 154, 106],
                Self::Cougar if t < 0.70 => [255, 205, 0],
                Self::Cougar => [239, 51, 64],
                Self::Swan => unreachable!("diagonal tile is not a stripe"),
            }
        };
        // Fractional-period filtering mixes across the tile seam in encoded sRGB.
        let fraction = ((position - left) * 256.0).round() as u32;
        let from = texel(left);
        let to = texel(left + 1.0);
        let [r, g, b] = std::array::from_fn(|i| {
            ((from[i] * (256 - fraction) + to[i] * fraction + 127) >> 8) as u8
        });
        Color::rgb(r, g, b)
    }
}

fn pattern(
    sample: Sample,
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
    if matches!(sample, Sample::Swan) {
        return diagonal_tiles(scene, parent, size, scale);
    }
    let across = matches!(sample, Sample::Cougar);
    let length = if across {
        *size.width()
    } else {
        *size.height()
    };
    let logical = |pixels| (f64::from(pixels) / scale) as f32;
    let mut start = 0;
    let mut color = sample.paint(0, scale);
    for end in 1..=length {
        let next = if end < length {
            sample.paint(end, scale)
        } else {
            WHITE
        };
        if color != next {
            let (a, b) = (logical(start), logical(end));
            let bounds = if across {
                Rect::from_edges(a, 0.0, b, logical(*size.height()))
            } else {
                Rect::from_edges(0.0, a, logical(*size.width()), b)
            };
            if color != WHITE
                && let Some(bounds) = bounds
            {
                let quad = Quad::new(bounds, Fill::Solid(color.into()));
                scene.insert(
                    Some(parent),
                    Node::default().with_draw(Some(Primitive::Quad(quad))),
                )?;
            }
            start = end;
            color = next;
        }
    }
    Ok(())
}

fn diagonal_tiles(
    scene: &mut Scene,
    parent: NodeId,
    size: PhysicalSize,
    scale: f64,
) -> Result<(), SceneError> {
    const TILE: f64 = 50.0;
    let period = TILE * scale;
    // shortcut: nearest mask sampling at fractional periods, until CSS layer filtering matches.
    let texels = period.ceil().clamp(1.0, 4096.0) as i32;
    let pixels = (0..texels)
        .flat_map(|y| {
            (0..texels).map(move |x| {
                // The ordered hard stops include equality at only one of the edges.
                let diagonal = 2 * (x - y);
                if diagonal <= -texels || diagonal > texels {
                    255
                } else {
                    0
                }
            })
        })
        .collect();
    #[expect(clippy::expect_used, reason = "bounded size and exact byte count")]
    let tile = Bitmap::new(
        PhysicalSize::new(texels as u32, texels as u32),
        BitmapFormat::Mask8,
        pixels,
    )
    .expect("complete mask with bounded tile extent");
    let count = |pixels| (f64::from(pixels) / period).ceil() as u32;
    let edge = |index| (f64::from(index) * TILE) as f32;
    for y in 0..count(*size.height()) {
        for x in 0..count(*size.width()) {
            if let Some(bounds) = Rect::from_edges(edge(x), edge(y), edge(x + 1), edge(y + 1)) {
                let image = ImageQuad::new(tile.clone(), bounds).tinted(Color::rgb(0, 0, 0).into());
                scene.insert(Some(parent), Node::default().with_draw(Some(image.into())))?;
            }
        }
    }
    Ok(())
}

fn semantics(sample: Sample) -> TreeUpdate {
    let id = AccessId(0);
    let mut window = AccessNode::new(Role::Window);
    window.set_label(sample.title());
    TreeUpdate {
        nodes: vec![(id, window)],
        tree: Some(TreeInfo::new(id)),
        tree_id: TreeId::ROOT,
        focus: id,
    }
}

fn window(sample: Sample, backend: Backend) -> anyhow::Result<()> {
    let mut last = None;
    let mut root = None;
    run_with(
        WindowOptions::new(sample.title(), 212, 124).with_accessibility(),
        backend,
        WHITE,
        move |ctx, event| {
            match event {
                AppEvent::Ready
                | AppEvent::Window(Event::Resized(_) | Event::ScaleFactorChanged(_)) => {
                    let size = ctx.window().physical_size();
                    let scale = ctx.window().scale_factor();
                    if last != Some((size, scale)) {
                        ctx.update_scene(|scene| pattern(sample, scene, &mut root, size, scale))
                            .map_err(UiError::from)?;
                        last = Some((size, scale));
                    }
                }
                AppEvent::Window(Event::Accessibility(
                    AccessibilityEvent::InitialTreeRequested,
                )) => {
                    ctx.publish_accessibility(semantics(sample));
                }
                _ => {}
            }
            Ok(())
        },
    )
    .map(|_| ())
    .map_err(|error| anyhow::anyhow!("{error:#}"))
}

fn capture(sample: Sample, output: &Path) -> anyhow::Result<()> {
    let mut window = HeadlessWindow::new(PhysicalSize::default(), WHITE);
    let mut root = None;
    for (width, height, scale) in CASES {
        let physical = |logical| (f64::from(logical) * scale).round() as u32;
        let size = PhysicalSize::new(physical(width), physical(height));
        window.resize(size);
        window.set_scale_factor(scale as f32)?;
        window.update_scene(|scene| pattern(sample, scene, &mut root, size, scale))?;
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
    let mut command = args.next();
    let sample = if command.as_deref().is_some_and(|arg| arg == "--sample") {
        let name = args.next().context("sample name")?;
        command = args.next();
        match name.to_str() {
            Some("selfish-moose-79") => Sample::Moose,
            Some("tender-cougar-31") => Sample::Cougar,
            Some("foolish-swan-57") => Sample::Swan,
            _ => anyhow::bail!("unknown Galaxy pattern: {name:?}"),
        }
    } else {
        Sample::Moose
    };
    match command.as_deref().and_then(std::ffi::OsStr::to_str) {
        None => window(sample, Backend::Software),
        Some("--gpu") => window(sample, Backend::Gpu),
        Some("--capture") => capture(
            sample,
            Path::new(&args.next().context("capture directory")?),
        ),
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
        window.update_scene(|scene| pattern(Sample::Moose, scene, &mut root, size, scale))?;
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
    let tree = semantics(Sample::Moose);
    assert_eq!(tree.nodes.len(), 1);
    let (id, node) = &tree.nodes[0];
    assert_eq!(tree.focus, *id);
    assert_eq!(node.role(), Role::Window);
    assert!(node.children().is_empty());
    assert!(!node.supports_action(apex_runtime::accesskit::Action::Click));
    Ok(())
}

#[test]
fn three_color_bands_keep_their_hard_stops_on_resize() -> anyhow::Result<()> {
    let mut window = HeadlessWindow::new(PhysicalSize::default(), WHITE);
    let mut root = None;
    for (width, height, scale, period, yellow, red) in [
        (196, 86, 1.0, 120, 36, 84),
        (265, 155, 1.25, 150, 45, 105),
        (318, 186, 1.5, 180, 54, 126),
        (282, 72, 1.5, 180, 54, 126),
        (226, 182, 2.0, 240, 72, 168),
        (174, 36, 2.0, 240, 72, 168),
    ] {
        let size = PhysicalSize::new(width, height);
        window.resize(size);
        window.set_scale_factor(scale as f32)?;
        window.update_scene(|scene| pattern(Sample::Cougar, scene, &mut root, size, scale))?;
        assert!(window.render()?);
        for (i, &pixel) in window.pixels().iter().enumerate() {
            let x = i % width as usize % period;
            let expected = if x < yellow {
                0x28_9a_6a
            } else if x < red {
                0xff_cd_00
            } else {
                0xef_33_40
            };
            assert_eq!(pixel, expected, "{width}x{height} at {scale}, pixel {i}");
        }
        assert!(!window.render()?);
    }
    Ok(())
}

#[test]
fn diagonal_tiles_repeat_and_clip_at_integer_physical_periods() -> anyhow::Result<()> {
    let mut window = HeadlessWindow::new(PhysicalSize::default(), WHITE);
    let mut root = None;
    for (width, height, scale) in CASES.into_iter().filter(|case| case.2 != 1.25) {
        let physical = |size| (f64::from(size) * scale) as u32;
        let size = PhysicalSize::new(physical(width), physical(height));
        let period = physical(50) as usize;
        window.resize(size);
        window.set_scale_factor(scale as f32)?;
        window.update_scene(|scene| pattern(Sample::Swan, scene, &mut root, size, scale))?;
        assert!(window.render()?);
        for (y, row) in window
            .pixels()
            .chunks_exact(*size.width() as usize)
            .enumerate()
        {
            let y = y % period;
            for (x, &pixel) in row.iter().enumerate() {
                let x = x % period;
                let expected = if x + period.div_ceil(2) <= y || x > y + period / 2 {
                    0
                } else {
                    WHITE.rgb32()
                };
                assert_eq!(
                    pixel, expected,
                    "{width}x{height} at {scale}, tile ({x}, {y})"
                );
            }
        }
        assert!(!window.render()?);
    }
    Ok(())
}
