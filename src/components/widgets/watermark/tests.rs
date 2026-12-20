use std::cell::Cell;
use std::error::Error;

use apex::scene::{Primitive, Scene};

use super::*;
use crate::components::{PointerInput, Ui};

fn fonts() -> Result<TextSystem, TextError> {
    let mut text = TextSystem::without_system_fonts();
    // This trimmed fixture contains the i/l outlines used by apex-text tests.
    text.register_font(font_test_data::CANTARELL_VF_TRIMMED.to_vec())?;
    Ok(text)
}

fn images(scene: &Scene) -> Vec<ImageQuad> {
    scene
        .paint_items()
        .into_iter()
        .filter_map(|item| match item.draw() {
            Primitive::Image(image) => Some(image.clone()),
            _ => None,
        })
        .collect()
}

fn alpha(bitmap: &Bitmap, x: usize, y: usize) -> u8 {
    bitmap.bytes()[(y * *bitmap.size().width() as usize + x) * 4 + 3]
}

#[test]
fn rotation_uses_the_tile_origin_and_preserves_transparency() -> Result<(), Box<dyn Error>> {
    let mask = Bitmap::new(PhysicalSize::new(1, 1), BitmapFormat::Mask8, vec![255])?;
    // Clockwise 90 degrees sends (1,-4)..(3,-3) to (3,1)..(4,3).
    let bounds = Rect::from_xywh(1.0, -4.0, 2.0, 1.0).ok_or("glyph bounds")?;
    let glyph = ImageQuad::new(mask, bounds).tinted(Color::rgb(128, 128, 128).into());
    let bytes = raster_glyphs(&[glyph], PhysicalSize::new(6, 6), 1.0, 90.0, 0.25);
    let bitmap = Bitmap::new(PhysicalSize::new(6, 6), BitmapFormat::Rgba8Srgb, bytes)?;
    let nonzero: Vec<_> = (0..6)
        .flat_map(|y| (0..6).map(move |x| (x, y)))
        .filter(|&(x, y)| alpha(&bitmap, x, y) != 0)
        .collect();
    assert_eq!(nonzero, vec![(3, 1), (3, 2)]);
    assert_eq!(alpha(&bitmap, 3, 1), 64);
    assert_eq!(bitmap.bytes()[(6 + 3) * 4], 128);
    assert_eq!(alpha(&bitmap, 0, 0), 0);
    Ok(())
}

#[test]
fn defaults_and_finite_normalization_keep_explicit_alpha() {
    let default = WatermarkSpec::default();
    assert_eq!(default.angle_deg, 0.0);
    assert_eq!(default.opacity, 0.3);
    assert_eq!(default.tile_size, [32.0; 2]);
    assert_eq!(default.gap, [0.0; 2]);
    assert_eq!(default.offset, [0.0; 2]);
    assert_eq!(default.font_size, 14.0);
    assert_eq!(default.line_height, 14.0);
    assert_eq!(default.font_weight, 400);
    assert_eq!(default.color, Color::rgb(128, 128, 128));
    assert_eq!(WatermarkSpec::new("ill", -22.0, 0.12).opacity, 0.12);
    assert_eq!(WatermarkSpec::new("ill", -382.0, 2.0).angle_deg, -22.0);
    assert_eq!(WatermarkSpec::new("ill", 0.0, -1.0).opacity, 0.0);
    let invalid = WatermarkSpec::new("ill", f32::NAN, f32::NAN)
        .with_gap([f32::NAN, -1.0])
        .with_offset([f32::INFINITY, f32::NEG_INFINITY]);
    assert_eq!(invalid.angle_deg, 0.0);
    assert_eq!(invalid.opacity, 0.3);
    assert_eq!(invalid.gap, [0.0; 2]);
    assert_eq!(invalid.offset, [0.0; 2]);
    let larger = WatermarkSpec::new("ill", 0.0, 0.3).with_font_size(28.0);
    assert_eq!(larger.font_size, 28.0);
    assert_eq!(larger.line_height, 14.0);
}

#[test]
fn fractional_canvas_uses_width_and_auto_height_at_each_dpi() -> Result<(), Box<dyn Error>> {
    let mut text = fonts()?;
    let spec = Rc::new(
        WatermarkSpec::new("ill", -22.0, 0.3)
            .with_font_family("Cantarell")
            .with_tile_size([32.1, 33.2])
            .with_gap([2.2, 3.4])
            .with_offset([3.0, 8.0]),
    );
    let [width, height] = spec.extent().map(f64::from);
    for scale in [1.25, 1.5, 1.75, 2.0] {
        let (bitmap, extent) = spec.rasterize(&mut text, scale)?;
        let cell_width = (width * scale).floor() as u32;
        let cell_height = (height * scale).floor() as u32;
        assert_eq!(
            bitmap.size(),
            PhysicalSize::new(cell_width * 16, cell_height * 16)
        );
        assert_eq!(extent[0], (width * 16.0) as f32);
        assert_eq!(
            extent[1],
            (width * f64::from(cell_height) / f64::from(cell_width) * 16.0) as f32
        );
        assert_ne!(extent[1], (height * 16.0) as f32);
        assert!(bitmap.bytes().chunks_exact(4).any(|pixel| pixel[3] != 0));
        let mut cache = Some(Box::new(CachedTile {
            spec: Rc::clone(&spec),
            scale_bits: scale.to_bits(),
            bitmap: bitmap.clone(),
            extent,
            global: None,
        }));
        let bounds = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).ok_or("fractional bounds")?;
        let draws = spec.paint(&mut text, &mut cache, bounds, scale)?;
        let first = draws.first().ok_or("fractional draw")?;
        assert_eq!(first.source(), [0, 0, cell_width * 16, cell_height * 16]);
        assert_eq!(first.bounds().size(), extent);
        for y in 0..cell_height as usize {
            for x in 0..cell_width as usize {
                assert_eq!(
                    alpha(&bitmap, x, y),
                    alpha(&bitmap, x + cell_width as usize, y + cell_height as usize)
                );
            }
        }
    }
    Ok(())
}

#[test]
fn real_text_angle_alpha_gaps_and_blank_lines_reach_tile_pixels() -> Result<(), Box<dyn Error>> {
    let base = WatermarkSpec::new("ill", 0.0, 1.0)
        .with_font_family("Cantarell")
        .with_tile_size([48.0, 64.0])
        .with_offset([4.0, 0.0])
        .with_gap([8.0, 4.0]);
    let mut text = fonts()?;
    let (opaque, _) = base.rasterize(&mut text, 1.0)?;
    let shaped = text.shape(
        "ill",
        TextStyle::with_all(Some("Cantarell"), 14.0, 400),
        None,
    )?;
    let glyphs = text.paint(
        &shaped,
        Point::default(),
        1.0,
        Color::rgb(128, 128, 128).into(),
    )?;
    assert!(
        !glyphs.is_empty(),
        "registered fixture must yield real glyph quads"
    );
    let (translucent, _) = WatermarkSpec {
        opacity: 0.25,
        ..base.clone()
    }
    .rasterize(&mut text, 1.0)?;
    let (rotated, _) = WatermarkSpec {
        angle_deg: 25.0,
        ..base.clone()
    }
    .rasterize(&mut text, 1.0)?;
    assert!(
        opaque.bytes() != rotated.bytes(),
        "rotation must change real glyph pixels"
    );
    let mut visible = false;
    for y in 0..64 {
        for x in 0..48 {
            let a = alpha(&opaque, x, y);
            visible |= a != 0;
            assert!(
                (i16::from(alpha(&translucent, x, y)) - (f32::from(a) * 0.25).round() as i16).abs()
                    <= 1
            );
        }
    }
    assert!(visible);
    for y in 0..68 {
        for x in 48..56 {
            assert_eq!(alpha(&opaque, x, y), 0);
        }
    }
    for y in 64..68 {
        for x in 0..56 {
            assert_eq!(alpha(&opaque, x, y), 0);
        }
    }
    // This bounded ill leaves gaps blank, but Naive clips only at the full canvas.
    // Move a known visible pixel into both gaps to guard against a mark-only clip.
    let (px, py) = (0..64)
        .flat_map(|y| (0..48).map(move |x| (x, y)))
        .find(|&(x, y)| alpha(&opaque, x, y) != 0)
        .ok_or("visible glyph")?;
    let (shifted_into_gaps, _) = base
        .clone()
        .with_offset([4.0 + 48.0 - px as f32, 64.0 - py as f32])
        .rasterize(&mut text, 1.0)?;
    assert_eq!(alpha(&shifted_into_gaps, 48, 64), alpha(&opaque, px, py));
    assert_ne!(alpha(&shifted_into_gaps, 48, 64), 0);
    // A newline containing no text still contributes one full baseline interval.
    let (multiline, _) = WatermarkSpec {
        text: "ill\n\nill".into(),
        ..base.clone()
    }
    .rasterize(&mut text, 1.0)?;
    for y in 0..14 {
        for x in 0..48 {
            assert_eq!(alpha(&multiline, x, y), alpha(&multiline, x, y + 28));
        }
    }
    for y in 14..28 {
        for x in 0..48 {
            assert_eq!(alpha(&multiline, x, y), 0);
        }
    }
    // The image atlas is a byte-for-byte repeated cell, including transparent gaps.
    for y in 0..68 {
        for x in 0..56 {
            assert_eq!(alpha(&opaque, x, y), alpha(&opaque, x + 56, y + 68));
        }
    }
    Ok(())
}

#[test]
fn mounted_watermark_covers_4k_and_8k_and_reuses_resize_cache() -> Result<(), Box<dyn Error>> {
    let spec = WatermarkSpec::new("ill", 0.0, 0.3).with_font_family("Cantarell");
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    let mut previous = None;
    for size in [PhysicalSize::new(3840, 2160), PhysicalSize::new(7680, 4320)] {
        ui.set_view(
            &mut scene,
            watermark_view(&spec, &UiConfig::new())
                .width(*size.width() as f32)
                .height(*size.height() as f32),
        )?;
        ui.sync(&mut scene, size, 1.0)?;
        let bounds = Rect::from_xywh(0.0, 0.0, *size.width() as f32, *size.height() as f32)
            .ok_or("viewport")?;
        let draws = images(&scene);
        assert_eq!(draws.len(), if *size.width() == 3840 { 40 } else { 135 });
        let area: f64 = draws
            .iter()
            .filter_map(|image| image.bounds().intersect(bounds))
            .map(|r| {
                let [w, h] = r.size();
                f64::from(w) * f64::from(h)
            })
            .sum();
        assert_eq!(area, f64::from(*size.width()) * f64::from(*size.height()));
        for item in scene.paint_items() {
            assert_eq!(*item.clip(), Some(bounds));
        }
        let bitmap = draws.first().ok_or("watermark image")?.bitmap();
        assert_eq!(bitmap.size(), PhysicalSize::new(512, 512));
        assert_eq!(bitmap.bytes().len(), 512 * 512 * 4);
        assert!(bitmap.bytes().chunks_exact(4).any(|pixel| pixel[3] != 0));
        if let Some(old) = previous {
            assert_eq!(bitmap, &old);
        }
        previous = Some(bitmap.clone());
        let revision = scene.revision();
        ui.sync(&mut scene, size, 1.0)?;
        assert_eq!(scene.revision(), revision);
    }
    let old = previous.ok_or("cached image")?;
    ui.sync(&mut scene, PhysicalSize::new(7680, 4320), 2.0)?;
    let draws = images(&scene);
    let bitmap = draws.first().ok_or("DPI image")?.bitmap();
    assert_ne!(bitmap, &old);
    assert_eq!(bitmap.size(), PhysicalSize::new(1024, 1024));
    assert_eq!(bitmap.bytes().len(), 1024 * 1024 * 4);
    Ok(())
}

#[test]
fn dpi_change_without_logical_resize_regenerates_only_that_ui_tile() -> Result<(), Box<dyn Error>> {
    let spec = WatermarkSpec::new("ill", 0.0, 0.3).with_font_family("Cantarell");
    let view = watermark_view(&spec, &UiConfig::new())
        .width(160.0)
        .height(96.0);
    let mut other_view = watermark_view(&spec, &UiConfig::new())
        .width(160.0)
        .height(96.0);
    other_view.paint.watermark = view.paint.watermark.clone();
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    let mut other_scene = Scene::default();
    let mut other_ui = Ui::new(&mut other_scene, fonts()?)?;
    ui.set_view(&mut scene, view)?;
    other_ui.set_view(&mut other_scene, other_view)?;
    ui.sync(&mut scene, PhysicalSize::new(160, 96), 1.0)?;
    other_ui.sync(&mut other_scene, PhysicalSize::new(160, 96), 1.0)?;
    let first_draws = images(&scene);
    let first = first_draws.first().ok_or("first image")?;
    assert_eq!(first.source(), [0, 0, 512, 512]);
    assert_eq!(first.bitmap().size(), PhysicalSize::new(512, 512));
    assert!(
        first
            .bitmap()
            .bytes()
            .chunks_exact(4)
            .any(|pixel| pixel[3] != 0)
    );
    let old = first.bitmap().clone();
    let other = images(&other_scene)
        .first()
        .ok_or("other image")?
        .bitmap()
        .clone();
    assert_ne!(old, other);
    assert_eq!(old.bytes(), other.bytes());
    let view_id = ui.view().ok_or("view")?;
    let logical_bounds = ui.bounds(view_id);
    assert!(ui.paint_dirty.is_empty());
    let painted = *ui.stats.painted();
    ui.sync(&mut scene, PhysicalSize::new(320, 192), 2.0)?;
    assert_eq!(ui.bounds(view_id), logical_bounds);
    assert!(*ui.stats.painted() > painted);
    assert!(ui.paint_dirty.is_empty());
    let fresh_draws = images(&scene);
    let fresh_image = fresh_draws.first().ok_or("DPI image")?;
    assert_eq!(fresh_image.source(), [0, 0, 1024, 1024]);
    let fresh = fresh_image.bitmap().clone();
    assert_ne!(fresh, old);
    assert_eq!(fresh.size(), PhysicalSize::new(1024, 1024));
    assert_eq!(fresh.bytes().len(), 4_194_304);
    other_ui.sync(&mut other_scene, PhysicalSize::new(160, 96), 1.0)?;
    assert_eq!(
        images(&other_scene).first().ok_or("other cache")?.bitmap(),
        &other
    );
    let revision = scene.revision();
    let painted = *ui.stats.painted();
    ui.sync(&mut scene, PhysicalSize::new(320, 192), 2.0)?;
    assert_eq!(scene.revision(), revision);
    assert_eq!(*ui.stats.painted(), painted);
    Ok(())
}

#[test]
fn empty_zero_opacity_and_removed_spec_clear_retained_ink() -> Result<(), Box<dyn Error>> {
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    let size = PhysicalSize::new(160, 96);
    let make = |spec: &WatermarkSpec| {
        watermark_view(spec, &UiConfig::new())
            .width(160.0)
            .height(96.0)
    };
    ui.set_view(&mut scene, make(&WatermarkSpec::new("ill", 0.0, 0.3)))?;
    ui.sync(&mut scene, size, 1.0)?;
    assert!(!images(&scene).is_empty());
    let id = ui.view().ok_or("view")?;
    for [width, height] in [[0.0, 96.0], [160.0, 0.0]] {
        ui.set_view(
            &mut scene,
            watermark_view(&WatermarkSpec::new("ill", 0.0, 0.3), &UiConfig::new())
                .width(width)
                .height(height),
        )?;
        ui.sync(&mut scene, size, 1.0)?;
        assert!(ui.bounds(id).is_none());
        assert!(images(&scene).is_empty());
        assert!(
            ui.nodes
                .get(&id)
                .ok_or("zero mounted")?
                .watermark_cache
                .is_none()
        );
        ui.set_view(&mut scene, make(&WatermarkSpec::new("ill", 0.0, 0.3)))?;
        ui.sync(&mut scene, size, 1.0)?;
        assert!(!images(&scene).is_empty());
    }
    for spec in [
        WatermarkSpec::new("ill", 0.0, 0.0),
        WatermarkSpec::default(),
    ] {
        ui.set_view(&mut scene, make(&spec))?;
        ui.sync(&mut scene, size, 1.0)?;
        assert!(images(&scene).is_empty());
        assert!(
            ui.nodes
                .get(&id)
                .ok_or("mounted")?
                .watermark_cache
                .is_none()
        );
    }
    ui.set_view(&mut scene, make(&WatermarkSpec::new("ill", 0.0, 0.3)))?;
    ui.sync(&mut scene, size, 1.0)?;
    ui.set_view(
        &mut scene,
        Element::column([])
            .with_role(Role::Presentation)
            .width(160.0)
            .height(96.0),
    )?;
    ui.sync(&mut scene, size, 1.0)?;
    assert!(images(&scene).is_empty());
    assert!(
        ui.nodes
            .get(&id)
            .ok_or("mounted")?
            .watermark_cache
            .is_none()
    );
    // A non-drawable initial native viewport never creates a watermark image.
    let mut empty_scene = Scene::default();
    let mut empty_ui = Ui::new(&mut empty_scene, fonts()?)?;
    empty_ui.set_view(&mut empty_scene, make(&WatermarkSpec::new("ill", 0.0, 0.3)))?;
    empty_ui.sync(&mut empty_scene, PhysicalSize::new(0, 96), 1.0)?;
    assert!(images(&empty_scene).is_empty());
    let empty_id = empty_ui.view().ok_or("empty viewport view")?;
    assert!(
        empty_ui
            .nodes
            .get(&empty_id)
            .ok_or("empty viewport mounted")?
            .watermark_cache
            .is_none()
    );
    Ok(())
}

#[test]
fn watermark_leaf_passes_buttons_and_preserves_child_hit_testing() -> Result<(), Box<dyn Error>> {
    let spec = WatermarkSpec::new("ill", 0.0, 0.3);
    let activated = Rc::new(Cell::new(0));
    let button = {
        let activated = Rc::clone(&activated);
        Element::button("under", move || activated.set(activated.get() + 1))
            .width(120.0)
            .height(80.0)
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    ui.set_view(
        &mut scene,
        Element::stack([button, watermark_view(&spec, &UiConfig::new())])
            .width(120.0)
            .height(80.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(120, 80), 1.0)?;
    let root = ui.view().ok_or("stack")?;
    let ids = ui.children(root).ok_or("children")?;
    let button_id = *ids.first().ok_or("button")?;
    let watermark_id = *ids.get(1).ok_or("watermark")?;
    assert_eq!(ui.bounds(button_id), ui.bounds(watermark_id));
    let point = Point::new(20.0, 20.0);
    assert_eq!(ui.hit_test(point), Some(button_id));
    ui.pointer_input(PointerInput::Down { extend: false }, Some(point))?;
    ui.pointer_input(PointerInput::Up, Some(point))?;
    assert_eq!(activated.get(), 1);
    // Preserve descendant-first traversal even for the dedicated watermark branch.
    let mut overlay = watermark_view(&spec, &UiConfig::new())
        .width(120.0)
        .height(80.0);
    overlay
        .children
        .push(Element::button("child", || {}).width(40.0).height(40.0));
    ui.set_view(&mut scene, overlay)?;
    ui.sync(&mut scene, PhysicalSize::new(120, 80), 1.0)?;
    let root = ui.view().ok_or("overlay")?;
    let child = *ui
        .children(root)
        .and_then(|ids| ids.first())
        .ok_or("child")?;
    assert_eq!(ui.hit_test(point), Some(child));
    Ok(())
}

#[test]
fn exceeded_image_group_or_bitmap_extent_returns_budget_error() -> Result<(), Box<dyn Error>> {
    let mut text = fonts()?;
    let mut cached = None;
    let huge = Rect::from_xywh(0.0, 0.0, 512.0 * 401.0, 10.0).ok_or("huge bounds")?;
    let spec = Rc::new(WatermarkSpec::new("ill", 0.0, 0.3));
    assert!(matches!(
        spec.paint(&mut text, &mut cached, huge, 1.0),
        Err(TextError::RasterBudget)
    ));
    let spec = Rc::new(
        WatermarkSpec::new("ill", 0.0, 0.3)
            .with_tile_size([4096.0; 2])
            .with_gap([1.0; 2]),
    );
    assert!(matches!(
        spec.paint(&mut text, &mut None, huge, 1.0),
        Err(TextError::RasterBudget)
    ));
    let oversized = Rc::new(WatermarkSpec::new("A\n".repeat(MAX_TEXT_BYTES), 0.0, 0.3));
    assert!(matches!(
        oversized.paint(&mut text, &mut None, huge, 1.0),
        Err(TextError::TextLength(_))
    ));
    // The 400-cell analytic count misses an extra column introduced by f32 stepping.
    let spec = Rc::new(WatermarkSpec::new("ill", 0.0, 0.3).with_tile_size([32.1; 2]));
    let fractional =
        Rect::from_xywh(0.0, 0.0, 20_543.998, 5_135.999_5).ok_or("fractional bounds")?;
    assert!(matches!(
        spec.paint(&mut text, &mut None, fractional, 1.0),
        Err(TextError::RasterBudget)
    ));
    Ok(())
}

fn rgba_at(bitmap: &Bitmap, x: usize, y: usize) -> [u8; 4] {
    let at = (y * *bitmap.size().width() as usize + x) * 4;
    std::array::from_fn(|channel| bitmap.bytes()[at + channel])
}

fn red_green_image() -> Result<Bitmap, TextError> {
    Ok(Bitmap::new(
        PhysicalSize::new(2, 1),
        BitmapFormat::Rgba8Srgb,
        vec![255, 0, 0, 255, 0, 255, 0, 255],
    )?)
}

#[test]
fn decoded_image_wins_over_text_and_uses_intrinsic_aspect_without_fonts()
-> Result<(), Box<dyn Error>> {
    let mut text = TextSystem::without_system_fonts();
    let image = red_green_image()?;
    let base = WatermarkSpec::new("A".repeat(MAX_TEXT_BYTES + 1), 0.0, 0.0)
        .with_image(Some(image))
        .with_tile_size([8.0; 2])
        .with_offset([2.0; 2]);
    for (dimensions, expected) in [
        ([None, None], [2, 1]),
        ([Some(0.0), None], [2, 1]),
        ([Some(4.0), None], [4, 2]),
        ([None, Some(2.0)], [4, 2]),
        ([Some(3.0), Some(5.0)], [3, 5]),
    ] {
        let spec = base
            .clone()
            .with_image_dimensions(dimensions[0], dimensions[1]);
        let (bitmap, _) = spec.rasterize(&mut text, 1.0)?;
        let visible: Vec<_> = (0..8)
            .flat_map(|y| (0..8).map(move |x| (x, y)))
            .filter(|&(x, y)| alpha(&bitmap, x, y) > 0)
            .collect();
        assert_eq!(visible.len(), expected[0] * expected[1]);
        assert!(
            visible
                .iter()
                .all(|&(x, y)| x >= 2 && x < 2 + expected[0] && y >= 2 && y < 2 + expected[1])
        );
        assert_eq!(rgba_at(&bitmap, 2, 2), [255, 0, 0, 255]);
    }
    let (bitmap, _) = base
        .clone()
        .with_image_dimensions(None, Some(2.0))
        .with_image_opacity(0.5)
        .rasterize(&mut text, 1.0)?;
    assert_eq!(rgba_at(&bitmap, 2, 2), [255, 0, 0, 128]);
    assert_eq!(rgba_at(&bitmap, 5, 3), [0, 255, 0, 128]);
    assert!(matches!(
        base.with_image_dimensions(Some(-1.0), None)
            .rasterize(&mut text, 1.0),
        Err(TextError::RasterBudget)
    ));
    Ok(())
}

#[test]
fn image_rotation_uses_canvas_origin_and_preserves_source_color() -> Result<(), Box<dyn Error>> {
    let spec = WatermarkSpec::new("ignored", 90.0, 0.0)
        .with_image(Some(red_green_image()?))
        .with_tile_size([6.0; 2])
        .with_offset([1.0, -4.0]);
    let (bitmap, _) = spec.rasterize(&mut TextSystem::without_system_fonts(), 1.0)?;
    assert_eq!(rgba_at(&bitmap, 3, 1), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&bitmap, 3, 2), [0, 255, 0, 255]);
    assert_eq!(rgba_at(&bitmap, 0, 0), [0; 4]);
    let visible: Vec<_> = (0..6)
        .flat_map(|y| (0..6).map(move |x| (x, y)))
        .filter(|&(x, y)| alpha(&bitmap, x, y) > 0)
        .collect();
    assert_eq!(visible, [(3, 1), (3, 2)]);
    Ok(())
}

#[test]
fn cross_layer_phase_uses_nominal_dimensions_and_full_coverage() -> Result<(), Box<dyn Error>> {
    let base = Rc::new(
        WatermarkSpec::default()
            .with_image(Some(red_green_image()?))
            .with_tile_size([4.0; 2])
            .with_cross(true),
    );
    let bounds = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("bounds")?;
    let draws = base.paint(
        &mut TextSystem::without_system_fonts(),
        &mut None,
        bounds,
        1.0,
    )?;
    let edges: Vec<_> = draws.iter().map(|image| image.bounds().edges()).collect();
    assert_eq!(
        edges,
        [
            [0.0, 0.0, 64.0, 64.0],
            [-62.0, -62.0, 2.0, 2.0],
            [2.0, -62.0, 66.0, 2.0],
            [-62.0, 2.0, 2.0, 66.0],
            [2.0, 2.0, 66.0, 66.0]
        ]
    );
    let area: f64 = draws
        .iter()
        .filter_map(|image| image.bounds().intersect(bounds))
        .map(|rect| {
            let [w, h] = rect.size();
            f64::from(w) * f64::from(h)
        })
        .sum();
    assert_eq!(area, 800.0);
    let gap = Rc::new(
        base.as_ref()
            .clone()
            .with_tile_size([8.0, 12.0])
            .with_gap([4.0, 6.0]),
    );
    let draws = gap.paint(
        &mut TextSystem::without_system_fonts(),
        &mut None,
        bounds,
        1.0,
    )?;
    assert_eq!(draws[1].bounds().edges(), [-188.0, -282.0, 4.0, 6.0]);
    assert_eq!(rgba_at(draws[0].bitmap(), 0, 0), [255, 0, 0, 255]);
    assert_eq!(rgba_at(draws[0].bitmap(), 12, 18), [255, 0, 0, 255]);
    Ok(())
}

#[test]
fn cross_covers_4k_8k_and_combined_budget_fails_without_partial_return()
-> Result<(), Box<dyn Error>> {
    let spec = Rc::new(
        WatermarkSpec::default()
            .with_image(Some(red_green_image()?))
            .with_cross(true),
    );
    let mut text = TextSystem::without_system_fonts();
    for (width, height, count) in [(3840.0, 2160.0, 94), (7680.0, 4320.0, 295)] {
        let bounds = Rect::from_xywh(0.0, 0.0, width, height).ok_or("bounds")?;
        let draws = spec.paint(&mut text, &mut None, bounds, 1.0)?;
        assert_eq!(draws.len(), count);
        let area: f64 = draws
            .iter()
            .filter_map(|image| image.bounds().intersect(bounds))
            .map(|rect| {
                let [w, h] = rect.size();
                f64::from(w) * f64::from(h)
            })
            .sum();
        assert_eq!(area, 2.0 * f64::from(width) * f64::from(height));
    }
    let huge = Rect::from_xywh(0.0, 0.0, 12000.0, 6000.0).ok_or("huge")?;
    assert!(matches!(
        spec.paint(&mut text, &mut None, huge, 1.0),
        Err(TextError::RasterBudget)
    ));
    assert_eq!(
        Rc::new(spec.as_ref().clone().with_cross(false))
            .paint(&mut text, &mut None, huge, 1.0)?
            .len(),
        288
    );
    Ok(())
}

#[test]
fn image_dpi_change_and_source_removal_clear_real_retained_ink() -> Result<(), Box<dyn Error>> {
    let image = red_green_image()?;
    let spec = Rc::new(WatermarkSpec::default().with_image(Some(image)));
    let bounds = Rect::from_xywh(0.0, 0.0, 160.0, 96.0).ok_or("bounds")?;
    let mut text = TextSystem::without_system_fonts();
    let mut cache = None;
    let first = spec.paint(&mut text, &mut cache, bounds, 1.0)?;
    let old = first[0].bitmap().clone();
    let second = spec.paint(&mut text, &mut cache, bounds, 2.0)?;
    assert_eq!(old.size(), PhysicalSize::new(512, 512));
    assert_eq!(second[0].bitmap().size(), PhysicalSize::new(1024, 1024));
    assert_eq!(rgba_at(&old, 0, 1), [0; 4]);
    assert_eq!(rgba_at(second[0].bitmap(), 0, 1), [255, 0, 0, 255]);
    assert_eq!(second[0].bounds().size(), first[0].bounds().size());
    let transparent = Rc::new(spec.as_ref().clone().with_image_opacity(0.0));
    assert!(
        transparent
            .paint(&mut text, &mut cache, bounds, 2.0)?
            .is_empty()
    );
    assert!(cache.is_none());
    let cleared = Rc::new(spec.as_ref().clone().with_image(None));
    assert!(
        cleared
            .paint(&mut text, &mut cache, bounds, 2.0)?
            .is_empty()
    );
    assert!(cache.is_none());
    let text_spec = Rc::new(
        WatermarkSpec::new("ill", 0.0, 1.0)
            .with_font_family("Cantarell")
            .with_image(Some(red_green_image()?))
            .with_image(None),
    );
    assert!(
        !text_spec
            .paint(&mut fonts()?, &mut cache, bounds, 1.0)?
            .is_empty()
    );
    assert!(
        cache
            .as_ref()
            .ok_or("text cache")?
            .bitmap
            .bytes()
            .chunks_exact(4)
            .any(|pixel| pixel[3] > 0)
    );
    Ok(())
}

#[test]
fn alignment_keeps_longest_line_and_moves_only_shorter_authored_line() -> Result<(), Box<dyn Error>>
{
    let base = WatermarkSpec::new("ill\ni", 0.0, 1.0)
        .with_font_family("Cantarell")
        .with_tile_size([64.0, 48.0])
        .with_offset([4.0, 0.0]);
    let mut text = fonts()?;
    let (left, _) = base.rasterize(&mut text, 1.0)?;
    let (center, _) = base
        .clone()
        .with_text_align(WatermarkTextAlign::Center)
        .rasterize(&mut text, 1.0)?;
    let (right, _) = base
        .with_text_align(WatermarkTextAlign::Right)
        .rasterize(&mut text, 1.0)?;
    for y in 0..14 {
        for x in 0..64 {
            assert_eq!(rgba_at(&left, x, y), rgba_at(&center, x, y));
            assert_eq!(rgba_at(&left, x, y), rgba_at(&right, x, y));
        }
    }
    let min_x = |bitmap: &Bitmap| {
        (14..28)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| alpha(bitmap, x, y) > 0)
            .map(|(x, _)| x)
            .min()
    };
    let l = min_x(&left).ok_or("left line")?;
    let c = min_x(&center).ok_or("center line")?;
    let r = min_x(&right).ok_or("right line")?;
    assert!(l < c && c < r);
    Ok(())
}

#[test]
fn normal_default_slot_drives_height_and_preserves_actual_body_button_input()
-> Result<(), Box<dyn Error>> {
    let clicked = Rc::new(Cell::new(0));
    let action = Rc::clone(&clicked);
    let body = Element::button("body", move || action.set(action.get() + 1))
        .key("body")
        .width(160.0)
        .height(80.0);
    let spec = WatermarkSpec::default().with_image(Some(red_green_image()?));
    let view = watermark_view_with_content(&spec, &UiConfig::new(), body)
        .key("container")
        .width(160.0)
        .flex_shrink(0.0);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    ui.set_view(&mut scene, Element::column([view]))?;
    ui.sync(&mut scene, PhysicalSize::new(200, 200), 1.0)?;
    let container = ui.find_by_key("container").ok_or("container")?;
    let body = ui.find_by_key("body").ok_or("body")?;
    let mark = *ui
        .children(container)
        .ok_or("children")?
        .get(1)
        .ok_or("mark")?;
    assert_eq!(
        ui.bounds(container).ok_or("bounds")?.edges(),
        [0.0, 0.0, 160.0, 80.0]
    );
    assert_eq!(ui.bounds(mark), ui.bounds(container));
    assert_eq!(ui.role(mark), Some(Role::Presentation));
    let point = Point::new(20.0, 20.0);
    assert_eq!(ui.hit_test(point), Some(body));
    ui.pointer_input(PointerInput::Down { extend: false }, Some(point))?;
    ui.pointer_input(PointerInput::Up, Some(point))?;
    assert_eq!(clicked.get(), 1);
    let ink = &ui.nodes.get(&mark).ok_or("watermark node")?.ink;
    assert!(scene.paint_items().iter().any(|item| {
        ink.contains(item.id())
            && matches!(item.draw(), Primitive::Image(_))
            && *item.clip() == ui.bounds(container)
    }));
    Ok(())
}

#[test]
fn alignment_measures_trailing_space_when_it_fits_or_hangs() -> Result<(), Box<dyn Error>> {
    let mut text = fonts()?;
    let style = TextStyle::with_all(Some("Cantarell"), 14.0, 400);
    let bare = text.shape("i", style, None)?;
    let shaped = text.shape("i   ", style, None)?;
    assert!(shaped.advance_width() > bare.advance_width());
    // Preserved whitespace that fits at a forced line end is not hanging.
    assert_eq!(shaped.advance_width(), shaped.size()[0]);
    let constrained = text.shape("i   ", style, Some(bare.advance_width()))?;
    assert!(constrained.advance_width() > constrained.size()[0]);
    let base = WatermarkSpec::new("ill\ni", 0.0, 1.0)
        .with_font_family("Cantarell")
        .with_tile_size([128.0, 48.0])
        .with_offset([4.0, 0.0])
        .with_text_align(WatermarkTextAlign::Center);
    let spaced = WatermarkSpec::new("ill     \ni", 0.0, 1.0)
        .with_font_family("Cantarell")
        .with_tile_size([128.0, 48.0])
        .with_offset([4.0, 0.0])
        .with_text_align(WatermarkTextAlign::Center);
    let (plain, _) = base.rasterize(&mut text, 1.0)?;
    let (space, _) = spaced.rasterize(&mut text, 1.0)?;
    for y in 0..14 {
        for x in 0..128 {
            assert_eq!(rgba_at(&plain, x, y), rgba_at(&space, x, y));
        }
    }
    let min_x = |bitmap: &Bitmap| {
        (14..28)
            .flat_map(|y| (0..128).map(move |x| (x, y)))
            .filter(|&(x, y)| alpha(bitmap, x, y) > 0)
            .map(|(x, _)| x)
            .min()
    };
    assert!(min_x(&space).ok_or("spaced line")? > min_x(&plain).ok_or("plain line")?);
    Ok(())
}

#[test]
fn debug_empty_content_clears_old_outlines_and_retained_cache() -> Result<(), Box<dyn Error>> {
    assert!(!WatermarkSpec::default().debug);
    let bounds = Rect::from_xywh(0.0, 0.0, 8.0, 8.0).ok_or("bounds")?;
    let mut text = TextSystem::without_system_fonts();
    let mut cache = None;
    let lines = Rc::new(
        WatermarkSpec::new("\n", 0.0, 0.0)
            .with_tile_size([4.0; 2])
            .with_gap([4.0; 2])
            .with_debug(true),
    );
    assert!(!lines.paint(&mut text, &mut cache, bounds, 1.0)?.is_empty());
    assert!(cache.is_some());
    let empty = Rc::new(WatermarkSpec::default().with_debug(true));
    assert!(empty.paint(&mut text, &mut cache, bounds, 1.0)?.is_empty());
    assert!(cache.is_none());
    let (bitmap, _) = empty.rasterize(&mut text, 1.0)?;
    assert!(bitmap.bytes().iter().all(|byte| *byte == 0));
    Ok(())
}

#[test]
fn empty_debug_rotation_clears_transformed_canvas_area_not_the_entire_tile()
-> Result<(), Box<dyn Error>> {
    let base = WatermarkSpec::new("", 90.0, 0.0)
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2])
        .with_debug(true);
    let mut text = TextSystem::without_system_fonts();
    let (turned, _) = base.rasterize(&mut text, 1.0)?;
    // A clockwise 90-degree clearRect occupies -8..0,0..8, so the positive-x
    // grey stroke survives. Empty content never adds a green stroke.
    assert_eq!(rgba_at(&turned, 0, 2), [128, 128, 128, 128]);
    assert_eq!(rgba_at(&turned, 2, 0), [128, 128, 128, 128]);
    assert_eq!(rgba_at(&turned, 1, 1), [0; 4]);
    let bounds = Rect::from_xywh(0.0, 0.0, 8.0, 8.0).ok_or("bounds")?;
    let mut cache = None;
    assert!(
        !Rc::new(base.clone())
            .paint(&mut text, &mut cache, bounds, 1.0)?
            .is_empty()
    );
    assert!(cache.is_some());
    let mut diagonal = base;
    diagonal.angle_deg = 45.0;
    let (diagonal, _) = diagonal.rasterize(&mut text, 1.0)?;
    // The transformed clear covers the y>x half of the positive quadrant.
    // These points lie wholly to either side, so no edge tolerance is needed.
    assert_eq!(rgba_at(&diagonal, 0, 2), [0; 4]);
    assert_eq!(rgba_at(&diagonal, 2, 0), [128, 128, 128, 128]);
    Ok(())
}

#[test]
fn debug_text_has_two_opaque_strokes_in_correct_source_over_order() -> Result<(), Box<dyn Error>> {
    let spec = WatermarkSpec::new("\n\n", 0.0, 0.0)
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2])
        .with_debug(true);
    let (bitmap, _) = spec.rasterize(&mut TextSystem::without_system_fonts(), 1.0)?;
    // The centered one-pixel ring covers 2/4 edge samples, 3/4 inner-corner
    // samples, and 1/4 outer-corner samples. Grey then CSS green yields these
    // exact Apex rounded source-over bytes; these are not browser golden pixels.
    assert_eq!(rgba_at(&bitmap, 0, 1), [43, 128, 43, 192]);
    assert_eq!(rgba_at(&bitmap, 3, 1), [43, 128, 43, 192]);
    assert_eq!(rgba_at(&bitmap, 0, 0), [26, 128, 26, 239]);
    assert_eq!(rgba_at(&bitmap, 4, 4), [55, 128, 55, 112]);
    assert_eq!(rgba_at(&bitmap, 1, 1), [0; 4]);
    assert_eq!(rgba_at(&bitmap, 5, 1), [0; 4]);
    Ok(())
}

#[test]
fn debug_rotate_changes_green_ring_but_keeps_grey_before_rotation() -> Result<(), Box<dyn Error>> {
    let base = WatermarkSpec::new("\n", 0.0, 0.0)
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2])
        .with_debug(true);
    let mut turned = base.clone();
    turned.angle_deg = 90.0;
    let mut text = TextSystem::without_system_fonts();
    let (straight, _) = base.rasterize(&mut text, 1.0)?;
    let (turned, _) = turned.rasterize(&mut text, 1.0)?;
    assert_eq!(rgba_at(&straight, 3, 1), [43, 128, 43, 192]);
    // Clockwise 90 degrees sends the green mark to -4..0,0..4. Its half-pixel
    // stroke still reaches column zero; grey stays in its authored rectangle.
    assert_eq!(rgba_at(&turned, 3, 1), [128, 128, 128, 128]);
    assert_eq!(rgba_at(&turned, 1, 0), [128, 128, 128, 128]);
    assert_eq!(rgba_at(&turned, 0, 1), [43, 128, 43, 192]);
    assert_eq!(rgba_at(&turned, 4, 1), [128, 128, 128, 128]);
    Ok(())
}

#[test]
fn debug_image_zero_alpha_keeps_grey_and_image_is_painted_after_it() -> Result<(), Box<dyn Error>> {
    let base = WatermarkSpec::default()
        .with_image(Some(red_green_image()?))
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2])
        .with_offset([2.0; 2])
        .with_debug(true);
    let mut text = TextSystem::without_system_fonts();
    let (transparent, _) = base
        .clone()
        .with_image_opacity(0.0)
        .rasterize(&mut text, 1.0)?;
    assert_eq!(rgba_at(&transparent, 0, 1), [128, 128, 128, 128]);
    assert_eq!(rgba_at(&transparent, 0, 0), [128, 128, 128, 191]);
    assert_eq!(rgba_at(&transparent, 4, 4), [128, 128, 128, 64]);
    assert_eq!(rgba_at(&transparent, 2, 2), [0; 4]);
    let (opaque, _) = base.rasterize(&mut text, 1.0)?;
    assert_eq!(rgba_at(&opaque, 2, 2), [255, 0, 0, 255]);
    assert_eq!(rgba_at(&opaque, 3, 2), [0, 255, 0, 255]);
    // The image branch has no green stroke, regardless of authored content.
    assert_eq!(rgba_at(&opaque, 0, 1), [128, 128, 128, 128]);
    Ok(())
}

#[test]
fn debug_stroke_width_stays_one_physical_pixel_across_dpi() -> Result<(), Box<dyn Error>> {
    let spec = WatermarkSpec::default()
        .with_image(Some(red_green_image()?))
        .with_image_opacity(0.0)
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2])
        .with_debug(true);
    let mut text = TextSystem::without_system_fonts();
    for (scale, side) in [(1.0, 128), (2.0, 256)] {
        let (bitmap, _) = spec.rasterize(&mut text, scale)?;
        assert_eq!(bitmap.size(), PhysicalSize::new(side, side));
        assert_eq!(rgba_at(&bitmap, 0, 2), [128, 128, 128, 128]);
        assert_eq!(rgba_at(&bitmap, 1, 2), [0; 4]);
        assert_eq!(rgba_at(&bitmap, 0, 0), [128, 128, 128, 191]);
    }
    Ok(())
}

#[test]
fn debug_cross_repeats_the_same_real_outlined_tile_in_two_layers() -> Result<(), Box<dyn Error>> {
    let spec = Rc::new(
        WatermarkSpec::new("\n", 0.0, 0.0)
            .with_tile_size([4.0; 2])
            .with_gap([4.0; 2])
            .with_debug(true)
            .with_cross(true),
    );
    let mut cache = None;
    let bounds = Rect::from_xywh(0.0, 0.0, 20.0, 20.0).ok_or("bounds")?;
    let draws = spec.paint(
        &mut TextSystem::without_system_fonts(),
        &mut cache,
        bounds,
        1.0,
    )?;
    assert_eq!(draws.len(), 5);
    assert_eq!(draws[1].bounds().edges(), [-126.0, -126.0, 2.0, 2.0]);
    for image in &draws {
        assert_eq!(image.bitmap().size(), PhysicalSize::new(128, 128));
        assert_eq!(rgba_at(image.bitmap(), 0, 1), [43, 128, 43, 192]);
        assert_eq!(rgba_at(image.bitmap(), 8, 9), [43, 128, 43, 192]);
    }
    Ok(())
}

#[test]
fn mounted_debug_toggle_and_empty_clear_real_scene_without_capturing_button()
-> Result<(), Box<dyn Error>> {
    let clicked = Rc::new(Cell::new(0));
    let build = |spec: &WatermarkSpec| {
        let action = Rc::clone(&clicked);
        Element::stack([
            Element::button("", move || action.set(action.get() + 1))
                .key("body")
                .padding(0.0)
                .width(8.0)
                .height(8.0),
            watermark_view(spec, &UiConfig::new()).key("mark"),
        ])
        .width(8.0)
        .height(8.0)
    };
    let base = WatermarkSpec::default()
        .with_image(Some(red_green_image()?))
        .with_image_opacity(0.0)
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2]);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    let size = PhysicalSize::new(12, 12);
    ui.set_view(&mut scene, build(&base.clone().with_debug(true)))?;
    ui.sync(&mut scene, size, 1.0)?;
    let body = ui.find_by_key("body").ok_or("body")?;
    let mark = ui.find_by_key("mark").ok_or("mark")?;
    assert_eq!(
        rgba_at(images(&scene).first().ok_or("debug image")?.bitmap(), 0, 1),
        [128, 128, 128, 128]
    );
    let point = Point::new(2.0, 2.0);
    assert_eq!(ui.hit_test(point), Some(body));
    ui.pointer_input(PointerInput::Down { extend: false }, Some(point))?;
    ui.pointer_input(PointerInput::Up, Some(point))?;
    assert_eq!(clicked.get(), 1);
    ui.set_view(&mut scene, build(&base))?;
    ui.sync(&mut scene, size, 1.0)?;
    assert!(images(&scene).is_empty());
    assert!(
        ui.nodes
            .get(&mark)
            .ok_or("mounted mark")?
            .watermark_cache
            .is_none()
    );
    let lines = WatermarkSpec::new("\n", 0.0, 0.0)
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2])
        .with_debug(true);
    ui.set_view(&mut scene, build(&lines))?;
    ui.sync(&mut scene, size, 1.0)?;
    assert_eq!(
        rgba_at(images(&scene).first().ok_or("text debug")?.bitmap(), 0, 1),
        [43, 128, 43, 192]
    );
    ui.set_view(
        &mut scene,
        build(&WatermarkSpec::default().with_debug(true)),
    )?;
    ui.sync(&mut scene, size, 1.0)?;
    assert!(images(&scene).is_empty());
    assert!(
        ui.nodes
            .get(&mark)
            .ok_or("empty mark")?
            .watermark_cache
            .is_none()
    );
    assert!(ui.paint_dirty.is_empty());
    Ok(())
}

#[test]
fn mounted_debug_dpi_change_updates_actual_source_with_same_logical_bounds()
-> Result<(), Box<dyn Error>> {
    let spec = WatermarkSpec::default()
        .with_image(Some(red_green_image()?))
        .with_image_opacity(0.0)
        .with_tile_size([4.0; 2])
        .with_gap([4.0; 2])
        .with_debug(true);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    ui.set_view(
        &mut scene,
        watermark_view(&spec, &UiConfig::new())
            .key("mark")
            .width(8.0)
            .height(8.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(32, 32), 1.0)?;
    let mark = ui.find_by_key("mark").ok_or("mark")?;
    let bounds = ui.bounds(mark);
    let before = images(&scene)
        .first()
        .ok_or("first image")?
        .bitmap()
        .clone();
    ui.sync(&mut scene, PhysicalSize::new(64, 64), 2.0)?;
    let after = images(&scene).first().ok_or("DPI image")?.bitmap().clone();
    assert_eq!(ui.bounds(mark), bounds);
    assert_eq!(before.size(), PhysicalSize::new(128, 128));
    assert_eq!(after.size(), PhysicalSize::new(256, 256));
    assert_eq!(rgba_at(&after, 0, 2), [128, 128, 128, 128]);
    assert_eq!(rgba_at(&after, 1, 2), [0; 4]);
    assert_eq!(after.bytes().len(), before.bytes().len() * 4);
    assert!(ui.paint_dirty.is_empty());
    Ok(())
}

fn opaque_image() -> Result<Bitmap, apex::scene::BitmapError> {
    Bitmap::new(
        PhysicalSize::new(1, 1),
        BitmapFormat::Rgba8Srgb,
        vec![255; 4],
    )
}

fn global_spec(angle: f32) -> Result<WatermarkSpec, apex::scene::BitmapError> {
    Ok(WatermarkSpec::default()
        .with_image(Some(opaque_image()?))
        .with_tile_size([4.0; 2])
        .with_global_rotate(angle))
}

#[test]
fn global_rotation_transforms_the_lattice_instead_of_adding_local_angles()
-> Result<(), Box<dyn Error>> {
    let base = WatermarkSpec::default()
        .with_image(Some(red_green_image()?))
        .with_tile_size([4.0; 2])
        .with_offset([1.0; 2]);
    let bounds = Rect::from_xywh(0.0, 0.0, 12.0, 12.0).ok_or("bounds")?;
    let mut text = TextSystem::without_system_fonts();
    let mut cache = None;
    let global = Rc::new(base.clone().with_global_rotate(90.0))
        .paint_at(&mut text, &mut cache, bounds, bounds, 1.0)?;
    assert!(
        global
            .iter()
            .any(|image| image.bitmap().bytes().chunks_exact(4).any(|p| p[3] > 0))
    );
    let mut summed = base;
    summed.angle_deg = 90.0;
    let (summed, _) = summed.rasterize(&mut text, 1.0)?;
    assert!(summed.bytes().chunks_exact(4).all(|p| p[3] == 0));
    Ok(())
}

#[test]
fn global_finite_square_uses_viewport_size_and_container_top_left_origin()
-> Result<(), Box<dyn Error>> {
    let spec = Rc::new(global_spec(360.0)?);
    let tile = CachedTile {
        spec: Rc::clone(&spec),
        scale_bits: 1.0_f64.to_bits(),
        bitmap: opaque_image()?,
        extent: [1.0; 2],
        global: None,
    };
    let viewport = Rect::from_xywh(0.0, 0.0, 4.0, 4.0).ok_or("viewport")?;
    let bounds = Rect::from_xywh(37.0, 21.0, 30.0, 4.0).ok_or("bounds")?;
    let images = raster_global(&spec, &tile, bounds, viewport, 1.0)?;
    let image = images.first().ok_or("image")?;
    assert_eq!(image.bounds().edges(), bounds.edges());
    assert_eq!(rgba_at(image.bitmap(), 0, 0), [255; 4]);
    assert_eq!(rgba_at(image.bitmap(), 20, 0), [0; 4]);
    // A local 360-degree rotation would still repeat through column 20.
    assert_eq!(spec.global_angle_deg, 360.0);
    Ok(())
}

#[test]
fn lattice_bilinear_sampling_premultiplies_transparent_color() -> Result<(), Box<dyn Error>> {
    let spec = Rc::new(global_spec(90.0)?);
    let tile = CachedTile {
        spec,
        scale_bits: 1.0_f64.to_bits(),
        bitmap: Bitmap::new(
            PhysicalSize::new(2, 1),
            BitmapFormat::Rgba8Srgb,
            vec![255, 0, 0, 128, 0, 0, 255, 0],
        )?,
        extent: [2.0, 1.0],
        global: None,
    };
    let rgba = sample_lattice(&tile, 1.0, 0.5);
    assert!((rgba[0] - 64.0 / 255.0).abs() < 1e-12);
    assert!((rgba[3] - 64.0 / 255.0).abs() < 1e-12);
    assert_eq!(rgba[1], 0.0);
    assert_eq!(rgba[2], 0.0);
    assert_eq!(sample_lattice(&tile, -1.0, 0.5), rgba);
    Ok(())
}

#[test]
fn global_cross_changes_phase_without_regenerating_or_rotating_the_local_cell()
-> Result<(), Box<dyn Error>> {
    let base = global_spec(-31.0)?
        .with_gap([3.0, 2.0])
        .with_offset([1.0; 2]);
    let bounds = Rect::from_xywh(0.0, 0.0, 16.0, 12.0).ok_or("bounds")?;
    let mut text = TextSystem::without_system_fonts();
    let mut plain_cache = None;
    let plain = Rc::new(base.clone()).paint_at(&mut text, &mut plain_cache, bounds, bounds, 1.0)?;
    let mut cross_cache = None;
    let cross = Rc::new(base.with_cross(true)).paint_at(
        &mut text,
        &mut cross_cache,
        bounds,
        bounds,
        1.0,
    )?;
    assert_eq!(plain.len(), 1);
    assert_eq!(cross.len(), 1);
    assert_ne!(plain[0].bitmap().bytes(), cross[0].bitmap().bytes());
    assert_eq!(
        plain_cache.as_ref().ok_or("plain cell")?.bitmap.bytes(),
        cross_cache.as_ref().ok_or("cross cell")?.bitmap.bytes()
    );
    Ok(())
}

#[test]
fn global_output_cache_reuses_cell_but_tracks_viewport_and_fractional_bounds()
-> Result<(), Box<dyn Error>> {
    let spec = Rc::new(global_spec(27.0)?.with_tile_size([4.1, 5.3]));
    let bounds = Rect::from_xywh(0.25, 0.75, 9.25, 7.5).ok_or("bounds")?;
    let viewport = Rect::from_xywh(0.0, 0.0, 10.0, 8.0).ok_or("viewport")?;
    let mut text = TextSystem::without_system_fonts();
    let mut cache = None;
    let first = spec.paint_at(&mut text, &mut cache, bounds, viewport, 1.5)?;
    let cell = cache.as_ref().ok_or("cell")?.bitmap.clone();
    let again = spec.paint_at(&mut text, &mut cache, bounds, viewport, 1.5)?;
    assert_eq!(first[0].bitmap(), again[0].bitmap());
    let larger = Rect::from_xywh(0.0, 0.0, 20.0, 8.0).ok_or("larger")?;
    let resized = spec.paint_at(&mut text, &mut cache, bounds, larger, 1.5)?;
    assert_eq!(cache.as_ref().ok_or("cell")?.bitmap, cell);
    assert_ne!(resized[0].bitmap(), first[0].bitmap());
    assert_eq!(first[0].bitmap().size(), PhysicalSize::new(14, 12));
    assert_eq!(first[0].bounds().edges()[..2], [0.25, 0.75]);
    Ok(())
}

#[test]
fn fullscreen_visual_escapes_zero_ancestor_and_tracks_resize_dpi_and_minimize()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(19.0)?.with_fullscreen(true).with_z_index(23);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(
        &mut scene,
        Element::column([watermark_view(&spec, &UiConfig::new()).key("fixed")])
            .width(0.0)
            .height(0.0)
            .clip(true),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let mark = ui.find_by_key("fixed").ok_or("fixed")?;
    assert!(ui.bounds(mark).is_none());
    let portal = ui.nodes[&mark]
        .watermark_portal
        .as_ref()
        .ok_or("portal")?
        .id;
    let item = scene
        .paint_items()
        .into_iter()
        .find(|p| matches!(p.draw(), Primitive::Image(_)))
        .ok_or("item")?;
    assert_eq!(*item.layer(), 23);
    assert_eq!(item.clip().ok_or("clip")?.edges(), [0.0, 0.0, 12.0, 10.0]);
    let bitmap = images(&scene)[0].bitmap().clone();
    ui.sync(&mut scene, PhysicalSize::new(24, 20), 2.0)?;
    assert_eq!(images(&scene)[0].bitmap().size(), PhysicalSize::new(24, 20));
    assert_ne!(images(&scene)[0].bitmap(), &bitmap);
    assert_eq!(
        ui.nodes[&mark]
            .watermark_portal
            .as_ref()
            .ok_or("portal")?
            .id,
        portal
    );
    ui.sync(&mut scene, PhysicalSize::new(30, 20), 2.0)?;
    assert_eq!(
        scene.paint_items()[0].clip().ok_or("resize clip")?.edges(),
        [0.0, 0.0, 15.0, 10.0]
    );
    ui.sync(&mut scene, PhysicalSize::new(0, 0), 2.0)?;
    assert!(scene.get(portal).is_none());
    assert!(images(&scene).is_empty());
    ui.sync(&mut scene, PhysicalSize::new(24, 20), 2.0)?;
    assert_eq!(images(&scene)[0].bitmap().size(), PhysicalSize::new(24, 20));
    Ok(())
}

#[test]
fn fullscreen_portals_keep_keyed_root_order_and_stable_steady_scene() -> Result<(), Box<dyn Error>>
{
    let spec = global_spec(0.0)?.with_fullscreen(true);
    let build = |key| watermark_view(&spec, &UiConfig::new()).key(key);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.reconcile(&mut scene, ui.root, vec![build("a"), build("b")])?;
    ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
    let a = ui.children(ui.root).ok_or("root")?[0];
    let b = ui.children(ui.root).ok_or("root")?[1];
    let a_ink = ui.nodes[&a]
        .watermark_portal
        .as_ref()
        .ok_or("a portal")?
        .ink[0];
    let b_ink = ui.nodes[&b]
        .watermark_portal
        .as_ref()
        .ok_or("b portal")?
        .ink[0];
    ui.reconcile(&mut scene, ui.root, vec![build("b"), build("a")])?;
    ui.order_watermark_portals(&mut scene)?;
    ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
    let order: Vec<_> = scene
        .paint_items()
        .into_iter()
        .filter(|p| matches!(p.draw(), Primitive::Image(_)))
        .map(|p| *p.id())
        .collect();
    assert_eq!(order, [b_ink, a_ink]);
    let revision = scene.revision();
    ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
    assert_eq!(scene.revision(), revision);
    Ok(())
}

#[test]
fn nested_fullscreen_replacement_and_unmount_remove_only_owned_visuals()
-> Result<(), Box<dyn Error>> {
    let mut scene = Scene::default();
    let unrelated = scene.insert(None, apex::scene::Node::default())?;
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    let spec = global_spec(0.0)?.with_fullscreen(true);
    ui.set_view(
        &mut scene,
        Element::column([
            Element::column([watermark_view(&spec, &UiConfig::new()).key("fixed")]).key("nested"),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
    let mark = ui.find_by_key("fixed").ok_or("fixed")?;
    let portal = ui.nodes[&mark]
        .watermark_portal
        .as_ref()
        .ok_or("portal")?
        .id;
    let ink = ui.nodes[&mark]
        .watermark_portal
        .as_ref()
        .ok_or("portal")?
        .ink
        .clone();
    ui.set_view(&mut scene, Element::column([]))?;
    assert!(scene.get(portal).is_none());
    assert!(ink.into_iter().all(|id| scene.get(id).is_none()));
    assert!(scene.get(unrelated).is_some());
    ui.set_view(&mut scene, watermark_view(&spec, &UiConfig::new()))?;
    ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
    ui.unmount(&mut scene)?;
    assert!(scene.get(unrelated).is_some());
    assert!(images(&scene).is_empty());
    Ok(())
}

#[test]
fn fullscreen_to_local_removes_root_visual_and_restores_leaf_clip() -> Result<(), Box<dyn Error>> {
    let base = global_spec(0.0)?;
    let build = |spec: &WatermarkSpec| {
        Element::column([watermark_view(spec, &UiConfig::new()).key("mark")])
            .width(6.0)
            .height(4.0)
            .clip(true)
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, build(&base.clone().with_fullscreen(true)))?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let mark = ui.find_by_key("mark").ok_or("mark")?;
    let portal = ui.nodes[&mark]
        .watermark_portal
        .as_ref()
        .ok_or("portal")?
        .id;
    ui.set_view(&mut scene, build(&base))?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert!(scene.get(portal).is_none());
    assert!(ui.nodes[&mark].watermark_portal.is_none());
    for item in scene
        .paint_items()
        .into_iter()
        .filter(|p| matches!(p.draw(), Primitive::Image(_)))
    {
        assert_eq!(
            item.clip().ok_or("local clip")?.edges(),
            [0.0, 0.0, 6.0, 4.0]
        );
    }
    Ok(())
}

#[test]
fn fullscreen_zero_global_discards_default_slot_before_mount() -> Result<(), Box<dyn Error>> {
    let mounted = Rc::new(Cell::new(0));
    let count = Rc::clone(&mounted);
    let content = Element::column([])
        .key("slot")
        .on_mount(move |_| count.set(count.get() + 1));
    let spec = global_spec(0.0)?.with_fullscreen(true);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(
        &mut scene,
        watermark_view_with_content(&spec, &UiConfig::new(), content),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
    assert_eq!(mounted.get(), 0);
    assert!(ui.find_by_key("slot").is_none());
    assert!(!images(&scene).is_empty());
    Ok(())
}

#[test]
fn failed_global_output_budget_removes_old_portal_without_allocating_new_visual()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(12.0)?.with_fullscreen(true);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(
        &mut scene,
        watermark_view(&spec, &UiConfig::new()).key("mark"),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
    let mark = ui.find_by_key("mark").ok_or("mark")?;
    let portal = ui.nodes[&mark]
        .watermark_portal
        .as_ref()
        .ok_or("portal")?
        .id;
    scene.take_changes();
    assert!(
        ui.sync(&mut scene, PhysicalSize::new(5000, 5000), 1.0)
            .is_err()
    );
    assert!(scene.get(portal).is_none());
    assert!(ui.nodes[&mark].watermark_portal.is_none());
    assert!(images(&scene).is_empty());
    assert!(
        !scene
            .take_changes()
            .into_iter()
            .any(|change| matches!(change, apex::scene::SceneChange::Insert { .. }))
    );
    Ok(())
}

#[test]
fn fullscreen_leaf_does_not_capture_underlying_body_pointer() -> Result<(), Box<dyn Error>> {
    let clicked = Rc::new(Cell::new(0));
    let action = Rc::clone(&clicked);
    let spec = global_spec(0.0)?.with_fullscreen(true);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    ui.set_view(
        &mut scene,
        Element::stack([
            Element::button("", move || action.set(action.get() + 1))
                .key("body")
                .padding(0.0)
                .width(8.0)
                .height(8.0),
            watermark_view(&spec, &UiConfig::new()),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let body = ui.find_by_key("body").ok_or("body")?;
    let point = Point::new(2.0, 2.0);
    assert_eq!(ui.hit_test(point), Some(body));
    ui.pointer_input(PointerInput::Down { extend: false }, Some(point))?;
    ui.pointer_input(PointerInput::Up, Some(point))?;
    assert_eq!(clicked.get(), 1);
    Ok(())
}

#[test]
fn global_output_partitions_at_texture_limit_without_missing_seam_pixels()
-> Result<(), Box<dyn Error>> {
    let spec = Rc::new(global_spec(360.0)?);
    let bounds = Rect::from_xywh(0.0, 0.0, 4100.0, 1.0).ok_or("bounds")?;
    let tile = CachedTile {
        spec: Rc::clone(&spec),
        scale_bits: 1.0_f64.to_bits(),
        bitmap: opaque_image()?,
        extent: [1.0; 2],
        global: None,
    };
    let images = raster_global(&spec, &tile, bounds, bounds, 1.0)?;
    assert_eq!(images.len(), 2);
    assert_eq!(images[0].bitmap().size(), PhysicalSize::new(4096, 1));
    assert_eq!(images[1].bitmap().size(), PhysicalSize::new(4, 1));
    assert_eq!(images[0].bounds().edges()[2], images[1].bounds().edges()[0]);
    assert_eq!(rgba_at(images[0].bitmap(), 4095, 0), [255; 4]);
    assert_eq!(rgba_at(images[1].bitmap(), 0, 0), [255; 4]);
    Ok(())
}

#[test]
fn local_global_repaints_for_viewport_resize_even_with_unchanged_leaf_bounds()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(360.0)?;
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(
        &mut scene,
        watermark_view(&spec, &UiConfig::new())
            .key("local")
            .width(30.0)
            .height(4.0),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(4, 4), 1.0)?;
    let mark = ui.find_by_key("local").ok_or("local")?;
    let bounds = ui.bounds(mark).ok_or("local bounds")?;
    let bitmap = images(&scene)[0].bitmap().clone();
    ui.sync(&mut scene, PhysicalSize::new(8, 4), 1.0)?;
    assert_eq!(ui.bounds(mark).ok_or("local bounds")?, bounds);
    assert_ne!(images(&scene)[0].bitmap(), &bitmap);
    assert_eq!(rgba_at(&bitmap, 8, 0), [0; 4]);
    assert!(rgba_at(images(&scene)[0].bitmap(), 8, 0)[3] > 0);
    Ok(())
}

fn fixed_slot(spec: &WatermarkSpec, slot: Element) -> Element {
    watermark_view_with_content(spec, &UiConfig::new(), slot).key("wrapper")
}

fn same_scene_first_parent(
    scene: &mut Scene,
    id: NodeId,
    parent: NodeId,
) -> Result<(), apex::scene::SceneError> {
    let revision = scene.revision();
    scene.move_after(id, Some(parent), None)?;
    assert_eq!(scene.revision(), revision);
    Ok(())
}

#[test]
fn fixed_slot_matrix_mounts_real_content_and_preserves_branch_contracts()
-> Result<(), Box<dyn Error>> {
    for fullscreen in [false, true] {
        for angle in [0.0, 19.0] {
            for content_present in [false, true] {
                let mounts = Rc::new(Cell::new(0));
                let count = Rc::clone(&mounts);
                let spec = global_spec(angle)?.with_fullscreen(fullscreen);
                let content = Element::column([])
                    .key("slot")
                    .width(6.0)
                    .height(4.0)
                    .on_mount(move |_| count.set(count.get() + 1));
                let view = if content_present {
                    fixed_slot(&spec, content)
                } else {
                    watermark_view_with_content(&spec, &UiConfig::new(), Element::column([]))
                        .key("wrapper")
                };
                let mut scene = Scene::default();
                let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
                ui.set_view(&mut scene, view)?;
                ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
                let slot_mounted = content_present && !(fullscreen && angle == 0.0);
                assert_eq!(mounts.get(), usize::from(slot_mounted));
                assert_eq!(ui.find_by_key("slot").is_some(), slot_mounted);
                let wrapper = ui.find_by_key("wrapper").ok_or("wrapper")?;
                assert_eq!(
                    ui.nodes[&wrapper].fixed_portal.is_some(),
                    fullscreen && angle != 0.0
                );
                if let Some(portal) = ui.nodes[&wrapper].fixed_portal {
                    same_scene_first_parent(&mut scene, wrapper, portal)?;
                    assert_eq!(
                        ui.bounds(wrapper).ok_or("wrapper bounds")?.edges(),
                        [0.0, 0.0, 12.0, 10.0]
                    );
                    if let Some(slot) = ui.find_by_key("slot") {
                        same_scene_first_parent(&mut scene, slot, wrapper)?;
                        assert_eq!(ui.nodes[&slot].parent, Some(wrapper));
                    }
                    let mark = *ui.nodes[&wrapper].children.last().ok_or("mark")?;
                    assert!(ui.nodes[&mark].watermark_portal.is_none());
                    assert!(
                        !ui.nodes[&mark]
                            .paint
                            .watermark
                            .as_ref()
                            .ok_or("spec")?
                            .is_fullscreen()
                    );
                    assert!(
                        scene
                            .paint_items()
                            .iter()
                            .filter(|item| matches!(item.draw(), Primitive::Image(_)))
                            .all(|item| *item.layer() == 0)
                    );
                }
                ui.unmount(&mut scene)?;
                assert!(images(&scene).is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn fixed_slot_escapes_zero_clip_scroll_and_translation_but_keeps_inner_clip()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(19.0)?.with_fullscreen(true);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    let view = Element::scroll([fixed_slot(
        &spec,
        Element::column([Element::button("", || {})
            .key("slot")
            .padding(0.0)
            .width(8.0)
            .height(6.0)])
        .width(4.0)
        .height(3.0)
        .clip(true),
    )])
    .key("zero")
    .width(0.0)
    .height(0.0)
    .clip(true);
    ui.set_view(&mut scene, view)?;
    let zero = ui.find_by_key("zero").ok_or("zero")?;
    ui.nodes
        .get_mut(&zero)
        .ok_or("zero node")?
        .visual_translation = [35.0, 29.0];
    ui.nodes.get_mut(&zero).ok_or("zero node")?.scroll.offset = 17.0;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let wrapper = ui.find_by_key("wrapper").ok_or("wrapper")?;
    let slot = ui.find_by_key("slot").ok_or("slot")?;
    assert!(ui.bounds(zero).is_none());
    assert_eq!(
        ui.bounds(wrapper).ok_or("fixed")?.edges(),
        [0.0, 0.0, 12.0, 10.0]
    );
    assert_eq!(
        ui.bounds(slot).ok_or("slot bounds")?.edges(),
        [0.0, 0.0, 8.0, 6.0]
    );
    assert_eq!(
        ui.visible_bounds(slot).ok_or("visible slot")?.edges(),
        [0.0, 0.0, 4.0, 3.0]
    );
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(slot));
    let bitmap = images(&scene).first().ok_or("image")?.bitmap().clone();
    ui.sync(&mut scene, PhysicalSize::new(24, 20), 2.0)?;
    assert_eq!(
        ui.bounds(wrapper).ok_or("same logical")?.edges(),
        [0.0, 0.0, 12.0, 10.0]
    );
    assert_ne!(images(&scene)[0].bitmap(), &bitmap);
    ui.sync(&mut scene, PhysicalSize::new(30, 20), 2.0)?;
    assert_eq!(
        ui.bounds(wrapper).ok_or("resize")?.edges(),
        [0.0, 0.0, 15.0, 10.0]
    );
    ui.nodes
        .get_mut(&zero)
        .ok_or("zero node")?
        .visual_translation = [100.0, 80.0];
    ui.transform_dirty.insert(zero);
    ui.sync(&mut scene, PhysicalSize::new(30, 20), 2.0)?;
    assert_eq!(
        ui.bounds(slot).ok_or("transformed slot")?.edges(),
        [0.0, 0.0, 8.0, 6.0]
    );
    Ok(())
}

#[test]
fn fixed_slot_pointer_subtree_passes_body_and_tab_keyboard_still_activate()
-> Result<(), Box<dyn Error>> {
    let body_count = Rc::new(Cell::new(0));
    let slot_count = Rc::new(Cell::new(0));
    let body_action = Rc::clone(&body_count);
    let slot_action = Rc::clone(&slot_count);
    let spec = global_spec(19.0)?.with_fullscreen(true);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    ui.set_view(
        &mut scene,
        Element::stack([
            Element::button("", move || body_action.set(body_action.get() + 1))
                .key("body")
                .padding(0.0)
                .width(8.0)
                .height(8.0),
            fixed_slot(
                &spec,
                Element::button("", move || slot_action.set(slot_action.get() + 1))
                    .key("slot")
                    .padding(0.0)
                    .width(8.0)
                    .height(8.0),
            ),
        ]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let body = ui.find_by_key("body").ok_or("body")?;
    let slot = ui.find_by_key("slot").ok_or("slot")?;
    let point = Point::new(2.0, 2.0);
    assert_eq!(ui.hit_test(point), Some(body));
    ui.pointer_input(PointerInput::Down { extend: false }, Some(point))?;
    ui.pointer_input(PointerInput::Up, Some(point))?;
    assert_eq!(body_count.get(), 1);
    assert_eq!(slot_count.get(), 0);
    assert!(ui.focus_next(false));
    assert_eq!(ui.focused(), Some(slot));
    assert!(ui.activate_from_keyboard(slot));
    assert_eq!(slot_count.get(), 1);
    Ok(())
}

#[test]
fn local_to_fixed_cancels_existing_slot_pointer_press_without_losing_keyboard_focus()
-> Result<(), Box<dyn Error>> {
    let count = Rc::new(Cell::new(0));
    let spec = global_spec(19.0)?;
    let build = |full| {
        let action = Rc::clone(&count);
        fixed_slot(
            &spec.clone().with_fullscreen(full),
            Element::button("", move || action.set(action.get() + 1))
                .key("slot")
                .padding(0.0)
                .width(8.0)
                .height(8.0),
        )
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    ui.set_view(&mut scene, build(false))?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let slot = ui.find_by_key("slot").ok_or("slot")?;
    let point = Point::new(2.0, 2.0);
    assert_eq!(ui.hit_test(point), Some(slot));
    ui.pointer_input(PointerInput::Down { extend: false }, Some(point))?;
    assert!(ui.press.is_some());
    assert_eq!(ui.focused(), Some(slot));
    ui.set_view(&mut scene, build(true))?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert_eq!(ui.find_by_key("slot"), Some(slot));
    assert!(ui.press.is_none());
    ui.pointer_input(PointerInput::Up, Some(point))?;
    assert_eq!(count.get(), 0);
    assert_eq!(ui.focused(), Some(slot));
    assert!(ui.activate_from_keyboard(slot));
    assert_eq!(count.get(), 1);
    Ok(())
}

#[test]
fn fixed_slot_zero_nonzero_zero_removes_slot_focus_and_owned_portal() -> Result<(), Box<dyn Error>>
{
    let mounts = Rc::new(Cell::new(0));
    let build = |angle| -> Result<Element, Box<dyn Error>> {
        let count = Rc::clone(&mounts);
        Ok(fixed_slot(
            &global_spec(angle)?.with_fullscreen(true),
            Element::button("", || {})
                .key("slot")
                .padding(0.0)
                .width(8.0)
                .height(8.0)
                .on_mount(move |_| count.set(count.get() + 1)),
        ))
    };
    let mut scene = Scene::default();
    let unrelated = scene.insert(None, apex::scene::Node::default())?;
    let mut ui = Ui::new(&mut scene, fonts()?)?;
    ui.set_view(&mut scene, build(0.0)?)?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert_eq!(mounts.get(), 0);
    ui.set_view(&mut scene, build(19.0)?)?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert_eq!(mounts.get(), 1);
    let slot = ui.find_by_key("slot").ok_or("slot")?;
    let wrapper = ui.find_by_key("wrapper").ok_or("wrapper")?;
    let portal = ui.nodes[&wrapper].fixed_portal.ok_or("fixed portal")?;
    ui.focus_next(false);
    assert_eq!(ui.focused(), Some(slot));
    ui.set_view(&mut scene, build(0.0)?)?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert!(ui.find_by_key("slot").is_none());
    assert!(ui.focused().is_none());
    assert!(scene.get(slot).is_none());
    assert!(scene.get(portal).is_none());
    assert_eq!(ui.fixed_portal_count, 0);
    ui.unmount(&mut scene)?;
    assert!(scene.get(unrelated).is_some());
    Ok(())
}

#[test]
fn fixed_slot_keyed_reorder_downgrade_nested_removal_minimize_and_unmount()
-> Result<(), Box<dyn Error>> {
    let full = global_spec(19.0)?.with_fullscreen(true);
    let local = full.clone().with_fullscreen(false);
    let make = |key: &'static str, spec: &WatermarkSpec| {
        watermark_view_with_content(
            spec,
            &UiConfig::new(),
            Element::column([]).key(format!("slot-{key}")),
        )
        .key(key)
    };
    let mut scene = Scene::default();
    let unrelated = scene.insert(None, apex::scene::Node::default())?;
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(
        &mut scene,
        Element::column([make("a", &full), make("b", &full)]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let a = ui.find_by_key("a").ok_or("a")?;
    let b = ui.find_by_key("b").ok_or("b")?;
    let pa = ui.nodes[&a].fixed_portal.ok_or("pa")?;
    let pb = ui.nodes[&b].fixed_portal.ok_or("pb")?;
    assert_fixed_image_order(&ui, &scene, a, b)?;
    scene.take_changes();
    ui.set_view(
        &mut scene,
        Element::column([make("b", &full), make("a", &full)]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert_eq!(ui.find_by_key("a"), Some(a));
    assert_eq!(ui.find_by_key("b"), Some(b));
    assert_fixed_image_order(&ui, &scene, b, a)?;
    assert!(scene.take_changes().iter().any(|change| matches!(change, apex::scene::SceneChange::Move { id, parent: Some(parent), .. } if (*id == pa || *id == pb) && *parent == ui.root)));
    let revision = scene.revision();
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert_eq!(scene.revision(), revision);
    ui.set_view(
        &mut scene,
        Element::column([make("b", &full), make("a", &local)]),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert!(scene.get(pa).is_none());
    assert!(scene.get(a).is_some());
    assert!(ui.nodes[&a].fixed_portal.is_none());
    ui.sync(&mut scene, PhysicalSize::new(0, 0), 1.0)?;
    assert!(scene.get(pb).is_none());
    assert!(scene.get(b).is_some());
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let resumed = ui.nodes[&b].fixed_portal.ok_or("resumed")?;
    assert_ne!(resumed, pb);
    ui.set_view(&mut scene, Element::column([]))?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert!(scene.get(a).is_none());
    assert!(scene.get(b).is_none());
    assert!(scene.get(resumed).is_none());
    assert_eq!(ui.fixed_portal_count, 0);
    assert!(scene.get(unrelated).is_some());
    ui.set_view(&mut scene, make("new", &full))?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    ui.unmount(&mut scene)?;
    assert!(scene.get(unrelated).is_some());
    assert!(images(&scene).is_empty());
    Ok(())
}

#[test]
fn fixed_slot_component_update_reorders_portals_and_runs_real_cleanup() -> Result<(), Box<dyn Error>>
{
    let graph = apex::reactive::Reactive::default();
    let reverse = graph.signal(false);
    let cleans = Rc::new(Cell::new(0));
    let count = Rc::clone(&cleans);
    let signal = reverse.clone();
    let spec = global_spec(19.0)?.with_fullscreen(true);
    let view = Element::component(
        move |mut cx| -> Result<Element, crate::components::UiError> {
            let count = Rc::clone(&count);
            cx.on_unmount(move || count.set(count.get() + 1));
            let make = |key: &'static str| {
                watermark_view_with_content(&spec, &UiConfig::new(), Element::column([])).key(key)
            };
            Ok(if signal.get() {
                Element::column([make("b"), make("a")])
            } else {
                Element::column([make("a"), make("b")])
            })
        },
    );
    let mut scene = Scene::default();
    let mut ui = Ui::with_reactive(
        &mut scene,
        TextSystem::without_system_fonts(),
        graph.clone(),
    )?;
    ui.set_view(&mut scene, view)?;
    graph.flush(64);
    ui.apply_component_updates(&mut scene)?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let a = ui.find_by_key("a").ok_or("a")?;
    let b = ui.find_by_key("b").ok_or("b")?;
    let pa = ui.nodes[&a].fixed_portal.ok_or("pa")?;
    let pb = ui.nodes[&b].fixed_portal.ok_or("pb")?;
    assert_fixed_image_order(&ui, &scene, a, b)?;
    scene.take_changes();
    reverse.set(true);
    graph.flush(64);
    assert!(ui.apply_component_updates(&mut scene)?);
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert_eq!(ui.find_by_key("a"), Some(a));
    assert_eq!(ui.find_by_key("b"), Some(b));
    assert_fixed_image_order(&ui, &scene, b, a)?;
    assert!(scene.take_changes().iter().any(|change| matches!(change, apex::scene::SceneChange::Move { id, parent: Some(parent), .. } if (*id == pa || *id == pb) && *parent == ui.root)));
    ui.set_view(&mut scene, Element::column([]))?;
    assert_eq!(cleans.get(), 1);
    assert!(scene.get(pa).is_none());
    assert!(scene.get(pb).is_none());
    Ok(())
}

#[test]
fn fixed_slot_virtual_first_frame_and_scroll_remove_portals_with_rows() -> Result<(), Box<dyn Error>>
{
    let spec = global_spec(19.0)?.with_fullscreen(true);
    let list = Element::virtual_list(100, 10.0, move |row| {
        watermark_view_with_content(&spec, &UiConfig::new(), Element::column([]))
            .key(format!("fixed-{row}"))
    })?
    .key("list")
    .width(8.0)
    .height(10.0);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, list)?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let first_row = ui.find_by_key("k:fixed-0").ok_or("first row")?;
    let first = fixed_row_child(&ui, first_row)?;
    let portal = ui.nodes[&first].fixed_portal.ok_or("first frame portal")?;
    same_scene_first_parent(&mut scene, first, portal)?;
    assert_eq!(
        ui.bounds(first).ok_or("fixed bounds")?.edges(),
        [0.0, 0.0, 12.0, 10.0]
    );
    let list = ui.find_by_key("list").ok_or("list")?;
    assert!(ui.scroll_to(list, 500.0));
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert!(ui.find_by_key("k:fixed-0").is_none());
    assert!(scene.get(first_row).is_none());
    assert!(scene.get(first).is_none());
    assert!(scene.get(portal).is_none());
    let later_row = ui.find_by_key("k:fixed-50").ok_or("later row")?;
    let later = fixed_row_child(&ui, later_row)?;
    assert!(ui.nodes[&later].fixed_portal.is_some());
    assert_eq!(
        ui.bounds(later).ok_or("later bounds")?.edges(),
        [0.0, 0.0, 12.0, 10.0]
    );
    ui.unmount(&mut scene)?;
    assert!(images(&scene).is_empty());
    Ok(())
}

fn fixed_row_child(ui: &Ui, row: apex::core::NodeId) -> Result<apex::core::NodeId, Box<dyn Error>> {
    assert_eq!(ui.role(row), Some(crate::components::Role::ListItem));
    let child = ui.nodes[&row]
        .children
        .iter()
        .copied()
        .find(|id| ui.nodes[id].paint.fixed_watermark_container.is_some())
        .ok_or("real fixed subtree under keyed virtual row")?;
    assert_eq!(ui.nodes[&child].parent, Some(row));
    Ok(child)
}

fn assert_fixed_image_order(
    ui: &Ui,
    scene: &Scene,
    first: apex::core::NodeId,
    second: apex::core::NodeId,
) -> Result<(), Box<dyn Error>> {
    let items = scene.paint_items();
    let positions = |wrapper| -> Result<Vec<usize>, Box<dyn Error>> {
        let portal = ui.nodes[&wrapper]
            .fixed_portal
            .ok_or("owned fixed portal")?;
        assert_eq!(scene.parent(wrapper), Some(portal));
        assert_eq!(scene.parent(portal), Some(ui.root));
        let mut stack = vec![wrapper];
        let mut owned = Vec::new();
        while let Some(id) = stack.pop() {
            let node = &ui.nodes[&id];
            owned.push(id);
            owned.extend_from_slice(&node.ink);
            stack.extend_from_slice(&node.children);
        }
        let indices: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                owned.contains(item.id()) && matches!(item.draw(), Primitive::Image(_))
            })
            .map(|(index, _)| index)
            .collect();
        assert!(
            !indices.is_empty(),
            "fixed subtree has actual painted images"
        );
        Ok(indices)
    };
    let first = positions(first)?;
    let second = positions(second)?;
    assert!(
        first.last() < second.first(),
        "fixed image groups preserve complete logical source order"
    );
    Ok(())
}

#[test]
fn fixed_slot_scope_respects_container_z_and_external_layers() -> Result<(), Box<dyn Error>> {
    for z in [-3, 10, 12] {
        let spec = global_spec(19.0)?.with_fullscreen(true).with_z_index(z);
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
        let color: Rgba = Color::rgb(64, 96, 128).into();
        ui.set_view(
            &mut scene,
            Element::stack([
                Element::column([])
                    .key("external")
                    .background(color)
                    .width(8.0)
                    .height(8.0),
                fixed_slot(
                    &spec,
                    Element::column([])
                        .key("slot")
                        .background(color)
                        .width(8.0)
                        .height(8.0),
                ),
            ]),
        )?;
        ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
        let external = ui.find_by_key("external").ok_or("external")?;
        let slot = ui.find_by_key("slot").ok_or("slot")?;
        let external_node = scene
            .get(external)
            .ok_or("external node")?
            .clone()
            .with_layer(11);
        let slot_node = scene.get(slot).ok_or("slot node")?.clone().with_layer(1000);
        scene.update(external, external_node)?;
        scene.update(slot, slot_node)?;
        let items = scene.paint_items();
        let external_index = items
            .iter()
            .position(|item| *item.id() == external)
            .ok_or("external item")?;
        let slot_index = items
            .iter()
            .position(|item| *item.id() == slot)
            .ok_or("slot item")?;
        assert_eq!(slot_index < external_index, z < 11);
        let mut culled = Vec::new();
        scene.collect_paint_items_culled(ui.viewport_bounds().ok_or("viewport")?, &mut culled);
        assert_eq!(items, culled);
    }
    Ok(())
}

#[test]
fn fixed_slot_same_z_uses_logical_source_order_against_external_siblings()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(19.0)?.with_fullscreen(true).with_z_index(10);
    for fixed_first in [false, true] {
        let color: Rgba = Color::rgb(64, 96, 128).into();
        let fixed = fixed_slot(
            &spec,
            Element::column([])
                .key("slot")
                .background(color)
                .width(8.0)
                .height(8.0),
        );
        let external = Element::column([])
            .key("external")
            .background(color)
            .width(8.0)
            .height(8.0);
        let view = if fixed_first {
            Element::stack([fixed, external])
        } else {
            Element::stack([external, fixed])
        };
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
        ui.set_view(&mut scene, view)?;
        ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
        let external = ui.find_by_key("external").ok_or("external")?;
        let slot = ui.find_by_key("slot").ok_or("slot")?;
        let external_node = scene
            .get(external)
            .ok_or("external node")?
            .clone()
            .with_layer(10);
        scene.update(external, external_node)?;
        let items = scene.paint_items();
        let external_index = items
            .iter()
            .position(|item| *item.id() == external)
            .ok_or("external item")?;
        let slot_index = items
            .iter()
            .position(|item| *item.id() == slot)
            .ok_or("slot item")?;
        assert_eq!(slot_index < external_index, fixed_first);
    }
    Ok(())
}

#[test]
fn nested_fixed_slot_keeps_outer_scope_and_restores_children_before_remove()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(19.0)?.with_fullscreen(true);
    let nested = watermark_view_with_content(
        &spec.clone().with_z_index(1000),
        &UiConfig::new(),
        Element::column([]).key("inner-slot"),
    )
    .key("inner");
    let view = fixed_slot(
        &spec,
        Element::column([nested]).width(0.0).height(0.0).clip(true),
    );
    let mut scene = Scene::default();
    let unrelated = scene.insert(None, apex::scene::Node::default())?;
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let outer = ui.find_by_key("wrapper").ok_or("outer")?;
    let inner = ui.find_by_key("inner").ok_or("inner")?;
    let outer_portal = ui.nodes[&outer].fixed_portal.ok_or("outer portal")?;
    let inner_portal = ui.nodes[&inner].fixed_portal.ok_or("inner portal")?;
    assert_eq!(scene.parent(outer_portal), Some(ui.root));
    assert_eq!(scene.parent(inner_portal), Some(outer_portal));
    same_scene_first_parent(&mut scene, inner, inner_portal)?;
    assert_eq!(
        ui.bounds(inner).ok_or("inner bounds")?.edges(),
        [0.0, 0.0, 12.0, 10.0]
    );
    ui.set_view(&mut scene, Element::column([]))?;
    assert!(scene.get(outer).is_none());
    assert!(scene.get(inner).is_none());
    assert!(scene.get(outer_portal).is_none());
    assert!(scene.get(inner_portal).is_none());
    assert!(scene.get(unrelated).is_some());
    assert_eq!(ui.fixed_portal_count, 0);
    assert_eq!(ui.fixed_container_count, 0);
    Ok(())
}

#[test]
fn fixed_slot_failed_global_budget_clears_old_image_without_deleting_slot()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(19.0)?.with_fullscreen(true);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(
        &mut scene,
        fixed_slot(
            &spec,
            Element::column([]).key("slot").width(8.0).height(8.0),
        ),
    )?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let slot = ui.find_by_key("slot").ok_or("slot")?;
    let wrapper = ui.find_by_key("wrapper").ok_or("wrapper")?;
    let portal = ui.nodes[&wrapper].fixed_portal.ok_or("portal")?;
    assert!(!images(&scene).is_empty());
    assert!(
        ui.sync(&mut scene, PhysicalSize::new(5000, 5000), 1.0)
            .is_err()
    );
    assert!(images(&scene).is_empty());
    assert!(scene.get(slot).is_some());
    assert!(scene.get(portal).is_some());
    assert_eq!(ui.nodes[&slot].parent, Some(wrapper));
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert!(!images(&scene).is_empty());
    ui.unmount(&mut scene)?;
    assert!(scene.get(slot).is_none());
    assert!(scene.get(portal).is_none());
    Ok(())
}

#[test]
fn portal_source_order_preserves_parent_focus_ink_after_opaque_child() -> Result<(), Box<dyn Error>>
{
    for slot_container in [false, true] {
        let spec = global_spec(if slot_container { 19.0 } else { 0.0 })?.with_fullscreen(true);
        let make = |with_portal| {
            let mut parent = Element::button("", || {})
                .key("parent")
                .padding(0.0)
                .width(8.0)
                .height(8.0)
                .focus_outline(crate::components::FocusRingSpec::default());
            parent.children.push(
                Element::column([])
                    .key("child")
                    .width(8.0)
                    .height(8.0)
                    .background(Color::rgb(16, 32, 48).into()),
            );
            if with_portal {
                Element::stack([
                    parent,
                    if slot_container {
                        fixed_slot(&spec, Element::column([]))
                    } else {
                        watermark_view(&spec, &UiConfig::new())
                    },
                ])
            } else {
                Element::stack([parent])
            }
        };
        let mut scene = Scene::default();
        let mut ui = Ui::new(&mut scene, fonts()?)?;
        ui.set_view(&mut scene, make(true))?;
        ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
        assert!(ui.focus_next(false));
        ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
        let parent = ui.find_by_key("parent").ok_or("parent")?;
        let child = ui.find_by_key("child").ok_or("child")?;
        let ink = ui.nodes[&parent].ink.clone();
        assert!(!ink.is_empty());
        let items = scene.paint_items();
        let child_index = items
            .iter()
            .position(|item| *item.id() == child)
            .ok_or("child item")?;
        for id in &ink {
            let index = items
                .iter()
                .position(|item| item.id() == id)
                .ok_or("parent ink")?;
            assert!(index > child_index);
        }
        ui.set_view(&mut scene, make(false))?;
        ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
        assert!(!ui.portal_source_ordered);
        let items = scene.paint_items();
        let child_index = items
            .iter()
            .position(|item| *item.id() == child)
            .ok_or("child item")?;
        for id in &ui.nodes[&parent].ink {
            let index = items
                .iter()
                .position(|item| item.id() == id)
                .ok_or("parent ink")?;
            assert!(index > child_index);
        }
    }
    Ok(())
}

#[test]
fn fixed_slot_ignores_nonzero_outer_scroll_and_preserves_real_inner_scroll()
-> Result<(), Box<dyn Error>> {
    let spec = global_spec(19.0)?.with_fullscreen(true);
    let slot = Element::scroll([Element::column([])
        .key("inner-content")
        .width(6.0)
        .height(24.0)])
    .key("inner-scroll")
    .width(6.0)
    .height(4.0);
    let view = Element::scroll([
        Element::column([]).width(8.0).height(40.0),
        fixed_slot(&spec, slot),
    ])
    .key("outer-scroll")
    .width(8.0)
    .height(8.0);
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    ui.set_view(&mut scene, view)?;
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    let outer = ui.find_by_key("outer-scroll").ok_or("outer")?;
    let inner = ui.find_by_key("inner-scroll").ok_or("inner")?;
    let content = ui.find_by_key("inner-content").ok_or("content")?;
    let wrapper = ui.find_by_key("wrapper").ok_or("wrapper")?;
    assert!(ui.nodes[&outer].scroll.max >= 10.0);
    assert!(ui.nodes[&inner].scroll.max >= 6.0);
    assert!(ui.scroll_to(outer, 10.0));
    assert!(ui.scroll_to(inner, 6.0));
    ui.sync(&mut scene, PhysicalSize::new(12, 10), 1.0)?;
    assert_eq!(ui.nodes[&outer].scroll.offset, 10.0);
    assert_eq!(ui.nodes[&inner].scroll.offset, 6.0);
    assert_eq!(
        ui.bounds(wrapper).ok_or("wrapper bounds")?.edges(),
        [0.0, 0.0, 12.0, 10.0]
    );
    assert_eq!(
        ui.bounds(inner).ok_or("inner bounds")?.edges(),
        [0.0, 0.0, 6.0, 4.0]
    );
    assert_eq!(
        ui.bounds(content).ok_or("scrolled content")?.edges(),
        [0.0, -6.0, 6.0, 18.0]
    );
    assert_eq!(
        ui.visible_bounds(content)
            .ok_or("inner visible clip")?
            .edges(),
        [0.0, 0.0, 6.0, 4.0]
    );
    Ok(())
}

#[test]
fn fixed_slot_inherits_omitted_compositing_in_real_software_pixels() -> Result<(), Box<dyn Error>> {
    use apex::scene::{BlendMode, Fill, LayerSpec, Node, Quad};
    use apex::software::Framebuffer;
    let spec = global_spec(90.0)?
        .with_fullscreen(true)
        .with_image_opacity(0.0);
    let color = Color::rgb(200, 100, 50);
    let background = Color::rgb(100, 150, 200);
    let bounds = Rect::from_xywh(0.0, 0.0, 8.0, 8.0).ok_or("bounds")?;
    let build = |outer, inner| {
        Element::column([Element::column([fixed_slot(
            &spec,
            Element::column([])
                .width(8.0)
                .height(8.0)
                .background(color.into())
                .opacity(0.5)
                .key("pixel-slot"),
        )])
        .opacity(inner)
        .blend_mode(BlendMode::Normal)
        .width(0.0)
        .height(0.0)
        .clip(true)])
        .opacity(outer)
        .blend_mode(BlendMode::Multiply)
        .width(0.0)
        .height(0.0)
        .clip(true)
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    let mut prior_pixels = None;
    let mut prior_slot = None;
    for (outer, inner) in [(0.5, 0.5), (1.0, 1.0)] {
        ui.set_view(&mut scene, build(outer, inner))?;
        scene.clear_damage();
        ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
        assert!(scene.damage().is_full_redraw());
        let slot = ui.find_by_key("pixel-slot").ok_or("slot")?;
        if let Some(prior) = prior_slot {
            assert_eq!(slot, prior);
        }
        prior_slot = Some(slot);
        let wrapper = ui.find_by_key("wrapper").ok_or("wrapper")?;
        let portal = ui.nodes[&wrapper].fixed_portal.ok_or("portal")?;
        assert_eq!(scene.parent(wrapper), Some(portal));
        assert_eq!(scene.parent(portal), Some(ui.root));
        assert_eq!(ui.bounds(slot), Some(bounds));
        let item = scene
            .paint_items()
            .into_iter()
            .find(|item| *item.id() == slot)
            .ok_or("slot draw")?;
        let layer = item.layer_spec().ok_or("inherited spec")?;
        assert_eq!(layer.opacity(), outer * inner * 0.5);
        assert_eq!(layer.blend(), BlendMode::Multiply);
        assert_eq!(item.clip(), &Some(bounds));
        let mut actual = Framebuffer::default();
        actual.draw(
            PhysicalSize::new(8, 8),
            background,
            1.0,
            &scene.paint_items(),
        )?;
        // Ordinary retained Scene ancestors are the reference for Apex's current
        // inherited per-primitive contract; no portal or copied reference image.
        let mut expected_scene = Scene::default();
        let a = expected_scene.insert(
            None,
            Node::default().with_layer_spec(Some(
                LayerSpec::new()
                    .with_opacity(outer)
                    .with_blend(BlendMode::Multiply),
            )),
        )?;
        let b = expected_scene.insert(
            Some(a),
            Node::default().with_layer_spec(Some(LayerSpec::new().with_opacity(inner))),
        )?;
        expected_scene.insert(
            Some(b),
            Node::default()
                .with_draw(Some(Quad::new(bounds, Fill::Solid(color.into())).into()))
                .with_layer_spec(Some(LayerSpec::new().with_opacity(0.5))),
        )?;
        let mut expected = Framebuffer::default();
        expected.draw(
            PhysicalSize::new(8, 8),
            background,
            1.0,
            &expected_scene.paint_items(),
        )?;
        assert_eq!(actual.pixels(), expected.pixels());
        assert_ne!(actual.pixels()[4 * 8 + 4], background.rgb32());
        if let Some(pixels) = prior_pixels {
            assert_ne!(actual.pixels(), pixels);
        }
        prior_pixels = Some(actual.pixels().to_vec());
    }
    Ok(())
}

#[test]
fn nested_fixed_slot_compositing_uses_each_omitted_ancestor_once() -> Result<(), Box<dyn Error>> {
    use apex::scene::{BlendMode, PaintScratch};
    let spec = global_spec(90.0)?
        .with_fullscreen(true)
        .with_image_opacity(0.0);
    let build = |opacity, mode| {
        let inner = watermark_view_with_content(
            &spec,
            &UiConfig::new(),
            Element::column([])
                .width(8.0)
                .height(8.0)
                .background(Color::rgb(20, 100, 200).into())
                .key("nested-pixel-slot"),
        )
        .opacity(0.5)
        .key("inner-wrapper");
        let outer = watermark_view_with_content(
            &spec,
            &UiConfig::new(),
            Element::column([inner])
                .opacity(opacity)
                .blend_mode(mode)
                .width(0.0)
                .height(0.0)
                .clip(true)
                .key("middle"),
        )
        .opacity(0.5)
        .key("outer-wrapper");
        Element::column([outer])
            .opacity(0.5)
            .blend_mode(BlendMode::Multiply)
            .width(0.0)
            .height(0.0)
            .clip(true)
    };
    let mut scene = Scene::default();
    let mut ui = Ui::new(&mut scene, TextSystem::without_system_fonts())?;
    let mut prior_portals = None;
    for (opacity, mode) in [(0.25, BlendMode::Normal), (0.5, BlendMode::Screen)] {
        ui.set_view(&mut scene, build(opacity, mode))?;
        ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
        let outer = ui.find_by_key("outer-wrapper").ok_or("outer")?;
        let inner = ui.find_by_key("inner-wrapper").ok_or("inner")?;
        let outer_portal = ui.nodes[&outer].fixed_portal.ok_or("outer portal")?;
        let inner_portal = ui.nodes[&inner].fixed_portal.ok_or("inner portal")?;
        assert_eq!(scene.parent(inner_portal), Some(outer_portal));
        if let Some(prior) = prior_portals {
            assert_eq!((outer_portal, inner_portal), prior);
        }
        prior_portals = Some((outer_portal, inner_portal));
        let slot = ui.find_by_key("nested-pixel-slot").ok_or("slot")?;
        let expected = scene.paint_items();
        let item = expected
            .iter()
            .find(|item| *item.id() == slot)
            .ok_or("slot draw")?;
        let layer = item.layer_spec().ok_or("layer")?;
        assert_eq!(layer.opacity(), 0.5 * 0.5 * opacity * 0.5);
        assert_eq!(
            layer.blend(),
            if mode == BlendMode::Normal {
                BlendMode::Multiply
            } else {
                mode
            }
        );
        assert_eq!(item.clip().ok_or("clip")?.edges(), [0.0, 0.0, 8.0, 8.0]);
        let mut items = Vec::new();
        let mut scratch = PaintScratch::with_capacity(32);
        scene.collect_paint_items_with_scratch(&mut items, &mut scratch);
        assert_eq!(items, expected);
        scene.collect_paint_items_culled(
            Rect::from_xywh(0.0, 0.0, 8.0, 8.0).ok_or("viewport")?,
            &mut items,
        );
        assert_eq!(items, expected);
        let revision = scene.revision();
        ui.sync(&mut scene, PhysicalSize::new(8, 8), 1.0)?;
        assert_eq!(scene.revision(), revision);
    }
    Ok(())
}
