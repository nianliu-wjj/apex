//! Decoded frame publication through the retained UI, not a direct renderer fixture.

use std::time::Duration;

use apex::components::{ColorToken, Element, Role, Theme, widgets::Surface};
use apex::core::{Color, PhysicalSize, Rect};
use apex::reactive::Reactive;
use apex::scene::{Bitmap, BitmapFormat};
use apex_test::Harness;

#[test]
fn surface_replaces_clipped_frames_and_returns_to_themed_placeholder()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = Reactive::default();
    let frame = graph.signal(Surface::default());
    let theme = graph.signal(Theme::LIGHT);
    let background = Color::rgb(18, 19, 20);
    let mut harness = Harness::new(PhysicalSize::new(96, 72), 1.5, background, graph, {
        let (frame, theme) = (frame.clone(), theme.clone());
        move || {
            let (frame, theme) = (frame.clone(), theme.clone());
            Element::component(move |_| {
                Ok(
                    Element::column([frame.get().view("Video preview", [64.0, 18.0]).key("frame")])
                        .padding(8.0)
                        .width(50.0)
                        .height(36.0)
                        .clip(true)
                        .theme(theme.get()),
                )
            })
        }
    })?;
    let query = harness.query()?;
    let slot = query.find_by_label("Video preview").ok_or("image slot")?;
    assert_eq!(query.role(slot), Some(Role::Image));
    assert_eq!(query.bounds(slot), Rect::from_xywh(8.0, 8.0, 64.0, 18.0));
    let paint_count = query.paint_item_count();
    let initial = harness.pixels().to_vec();
    let sample = |h: &Harness, x: usize| h.pixels()[24 * 96 + x];
    assert_eq!(
        sample(&harness, 30),
        Theme::LIGHT.color(ColorToken::Disabled).rgb32()
    );
    assert_eq!(sample(&harness, 76), background.rgb32());

    let bitmap = Bitmap::new(
        PhysicalSize::new(2, 1),
        BitmapFormat::Rgba8Srgb,
        vec![255, 0, 0, 255, 0, 255, 0, 255],
    )?;
    frame.update(|surface| surface.set_frame(Some(bitmap.clone())));
    assert!(harness.run_frame()?);
    assert_eq!(
        sample(&harness, 52),
        0x00ff_0000,
        "clip must not rescale source"
    );
    assert_eq!(sample(&harness, 65), 0x0000_ff00);
    assert_eq!(sample(&harness, 76), background.rgb32());
    assert_eq!(harness.query()?.find_by_label("Video preview"), Some(slot));
    assert_eq!(harness.query()?.paint_item_count(), paint_count + 1);

    frame.update(|surface| surface.set_frame(Some(bitmap)));
    harness.advance(Duration::from_secs(1));
    assert!(!harness.run_frame()?, "same allocation is not a new frame");

    let replacement = Bitmap::new(
        PhysicalSize::new(2, 1),
        BitmapFormat::Rgba8Srgb,
        vec![0, 0, 0, 0, 0, 0, 255, 255],
    )?;
    frame.update(|surface| surface.set_frame(Some(replacement)));
    assert!(harness.run_frame()?);
    assert_eq!(sample(&harness, 52), initial[24 * 96 + 52]);
    assert_eq!(sample(&harness, 65), 0x0000_00ff);
    assert_eq!(harness.query()?.paint_item_count(), paint_count + 1);

    frame.update(|surface| surface.set_frame(None));
    assert!(harness.run_frame()?);
    assert_eq!(harness.pixels(), initial);
    assert_eq!(harness.query()?.paint_item_count(), paint_count);
    theme.set(Theme::DARK);
    assert!(harness.run_frame()?);
    assert_eq!(
        sample(&harness, 30),
        Theme::DARK.color(ColorToken::Disabled).rgb32()
    );
    assert_ne!(harness.pixels(), initial);
    assert!(!harness.run_frame()?);
    Ok(())
}
