//! Bitmap ownership, size budgets, atlas source bounds and tint.

extern crate apex as apex_base;
use apex_base::core::{Color, PhysicalSize, Rect};
use apex_base::scene::{Bitmap, BitmapError, BitmapFormat, ImageQuad};

#[test]
fn bitmap_validates_dimensions_lengths_and_shared_identity() -> Result<(), BitmapError> {
    for size in [
        PhysicalSize::new(0, 1),
        PhysicalSize::new(1, 0),
        PhysicalSize::new(4097, 1),
        PhysicalSize::new(1, 4097),
    ] {
        assert!(matches!(
            Bitmap::new(size, BitmapFormat::Mask8, vec![]),
            Err(BitmapError::Extent(_))
        ));
    }
    for format in [BitmapFormat::Mask8, BitmapFormat::Rgba8Srgb] {
        let size = PhysicalSize::new(2, 1);
        let length = 2 * format.bytes_per_pixel() as usize;
        assert!(
            matches!(Bitmap::new(size, format, vec![0; length - 1]), Err(BitmapError::Length { expected, actual }) if expected == length && actual == length - 1)
        );
        let bitmap = Bitmap::new(size, format, vec![0; length])?;
        let clone = bitmap.clone();
        let separate = Bitmap::new(size, format, vec![0; length])?;
        assert_eq!(bitmap, clone);
        assert_ne!(bitmap, separate);
        assert_eq!(bitmap.bytes().len(), length);
        assert_eq!(bitmap.size(), size);
        assert_eq!(bitmap.format(), format);
        let mut set = std::collections::HashSet::new();
        assert!(set.insert(bitmap.clone()));
        assert!(!set.insert(clone));
        assert!(set.insert(separate));
        assert!(format!("{bitmap:?}").contains("Bitmap"));
    }
    Ok(())
}

#[test]
fn image_source_bounds_are_exclusive_and_tint_is_retained() -> Result<(), Box<dyn std::error::Error>>
{
    let bitmap = Bitmap::new(PhysicalSize::new(2, 2), BitmapFormat::Mask8, vec![255; 4])?;
    let bounds = Rect::from_xywh(1.0, 2.0, 3.0, 4.0).ok_or("bounds")?;
    let image = ImageQuad::new(bitmap.clone(), bounds);
    assert_eq!(image.bitmap(), &bitmap);
    assert_eq!(image.bounds(), bounds);
    assert_eq!(image.source(), [0, 0, 2, 2]);
    for source in [[1, 0, 1, 1], [0, 1, 1, 1], [0, 0, 3, 1], [0, 0, 1, 3]] {
        assert!(
            matches!(image.clone().with_source(source), Err(BitmapError::Source(edges)) if edges == source)
        );
    }
    let tint = Color::rgb(1, 2, 3).into();
    let source = image.with_source([1, 1, 2, 2])?.tinted(tint);
    assert_eq!(source.source(), [1, 1, 2, 2]);
    assert_eq!(source.tint(), tint);
    Ok(())
}
