//! Independent pixel-center sampling at fractional DPI and integer texel boundaries.

extern crate apex as apex_base;
extern crate apex as apex_render;
use apex_base::core::{Color, PhysicalSize, Rect};
use apex_base::scene::{Bitmap, BitmapFormat, ImageQuad, Node, Scene};
use apex_render::software::Framebuffer;

#[test]
fn fractional_identity_images_preserve_every_cropped_texel_and_clip()
-> Result<(), Box<dyn std::error::Error>> {
    let size = PhysicalSize::new(120, 120);
    let samples: Vec<u8> = (0..120 * 120)
        .map(|index| {
            if (index % 120 + index / 120) % 2 == 0 {
                255
            } else {
                0
            }
        })
        .collect();
    let rgba = samples.iter().flat_map(|&v| [v, v, v, 255]).collect();
    let bitmaps = [
        Bitmap::new(size, BitmapFormat::Rgba8Srgb, rgba)?,
        Bitmap::new(size, BitmapFormat::Mask8, samples)?,
    ];
    let extent = PhysicalSize::new(288, 288);
    let bounds = Rect::from_xywh(16.0, 16.0, 111.0, 111.0).ok_or("image bounds")?;
    for bitmap in bitmaps {
        for numerator in [5_i64, 6, 7, 8] {
            for clipped in [false, true] {
                let mut scene = Scene::default();
                let clip = clipped
                    .then(|| Rect::from_xywh(18.0, 19.0, 82.0, 76.0).ok_or("clip"))
                    .transpose()?;
                scene.insert(
                    None,
                    Node::default()
                        .with_draw(Some(
                            ImageQuad::new(bitmap.clone(), bounds)
                                .with_source([3, 5, 114, 116])?
                                .into(),
                        ))
                        .with_clip(clip),
                )?;
                let mut buffer = Framebuffer::default();
                buffer.draw(
                    extent,
                    Color::rgb(0, 0, 0),
                    numerator as f32 / 4.0,
                    &scene.paint_items(),
                )?;
                let rgba = buffer.draw_transparent(
                    extent,
                    numerator as f32 / 4.0,
                    &scene.paint_items(),
                )?;
                // Exact rational physical centers, with a 1:1 logical/source crop.
                let (left, top, right, bottom) = if clipped {
                    (18, 19, 100, 95)
                } else {
                    (16, 16, 127, 127)
                };
                let mut differences = Vec::new();
                let mut rgba_differences = Vec::new();
                for y in 0..288_i64 {
                    for x in 0..288_i64 {
                        let center_x = (2 * x + 1) * 4;
                        let center_y = (2 * y + 1) * 4;
                        let covered = center_x >= left * 2 * numerator
                            && center_x < right * 2 * numerator
                            && center_y >= top * 2 * numerator
                            && center_y < bottom * 2 * numerator;
                        let expected = if covered {
                            let sx = (center_x - 32 * numerator) / (2 * numerator) + 3;
                            let sy = (center_y - 32 * numerator) / (2 * numerator) + 5;
                            if (sx + sy) % 2 == 0 { 0x00ff_ffff } else { 0 }
                        } else {
                            0
                        };
                        let actual = buffer.pixels()[(y * 288 + x) as usize];
                        if actual != expected {
                            differences.push((x, y, actual, expected));
                        }
                        let expected_rgba = if !covered {
                            [0; 4]
                        } else if expected == 0x00ff_ffff {
                            [255; 4]
                        } else if bitmap.format() == BitmapFormat::Rgba8Srgb {
                            [0, 0, 0, 255]
                        } else {
                            [0; 4]
                        };
                        let start = (y * 288 + x) as usize * 4;
                        if rgba[start..start + 4] != expected_rgba {
                            rgba_differences.push((x, y));
                        }
                    }
                }
                assert!(
                    differences.is_empty(),
                    "{:?}, DPI ratio {numerator}/4, clipped {clipped}: {} differing pixels, first {:?}",
                    bitmap.format(),
                    differences.len(),
                    differences.first()
                );
                assert!(
                    rgba_differences.is_empty(),
                    "transparent {:?}, DPI ratio {numerator}/4, clipped {clipped}: {} differing pixels, first {:?}",
                    bitmap.format(),
                    rgba_differences.len(),
                    rgba_differences.first()
                );
            }
        }
    }
    Ok(())
}
