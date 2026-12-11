use std::cell::Cell;
use std::error::Error;

use apex_scene::{Primitive, Scene};

use super::*;
use crate::{PointerInput, Ui};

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
