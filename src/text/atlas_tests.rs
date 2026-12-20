use super::*;

fn image(width: u32, height: u32, content: Content) -> Image {
    let mut image = Image::default();
    image.placement.width = width;
    image.placement.height = height;
    image.content = content;
    image.data =
        vec![128; (width * height) as usize * if content == Content::Mask { 1 } else { 4 }];
    image
}

#[test]
fn atlas_packing_validates_content_and_starts_separate_color_pages() -> Result<(), TextError> {
    let mut pages = Vec::new();
    assert!(pack(&mut pages, None)?.is_none());
    assert!(pack(&mut pages, Some(image(0, 1, Content::Mask)))?.is_none());
    assert!(matches!(
        pack(&mut pages, Some(image(1, 1, Content::SubpixelMask))),
        Err(TextError::RasterBudget)
    ));
    assert!(matches!(
        pack(&mut pages, Some(image(EDGE + 1, 1, Content::Mask))),
        Err(TextError::RasterBudget)
    ));
    let mut malformed = image(1, 1, Content::Mask);
    malformed.data.clear();
    assert!(matches!(
        pack(&mut pages, Some(malformed)),
        Err(TextError::RasterBudget)
    ));
    let (mask_page, mask_region) =
        pack(&mut pages, Some(image(2, 3, Content::Mask)))?.ok_or(TextError::RasterBudget)?;
    let (color_page, color_region) =
        pack(&mut pages, Some(image(2, 3, Content::Color)))?.ok_or(TextError::RasterBudget)?;
    assert_eq!((mask_page, color_page), (0, 1));
    assert_eq!(mask_region.source, [0, 0, 2, 3]);
    let color = Rgba::new(Color::rgb(20, 40, 60), 128);
    let color_bitmap = pages.pop().ok_or(TextError::RasterBudget)?.finish()?;
    let mask_bitmap = pages.pop().ok_or(TextError::RasterBudget)?.finish()?;
    let color_draw = color_region.draw(color_bitmap, [10.0, 20.0], 2.0, color)?;
    let mask_draw = mask_region.draw(mask_bitmap.clone(), [10.0, 20.0], 2.0, color)?;
    assert_eq!(color_draw.tint(), Rgba::new(Color::rgb(255, 255, 255), 128));
    assert_eq!(mask_draw.tint(), color);
    assert_eq!(mask_draw.bounds().edges(), [5.0, 10.0, 6.0, 11.5]);
    assert!(matches!(
        mask_region.draw(mask_bitmap, [f64::NAN, 0.0], 1.0, color),
        Err(TextError::RasterScale(_))
    ));
    Ok(())
}

#[test]
fn atlas_row_wrap_and_page_budget_are_bounded() -> Result<(), TextError> {
    let mut page = Page::new(BitmapFormat::Mask8);
    assert!(
        page.push(&image(EDGE - 1, 1, Content::Mask), BitmapFormat::Mask8)
            .is_some()
    );
    assert_eq!(
        page.push(&image(2, 1, Content::Mask), BitmapFormat::Mask8)
            .map(|r| r.source),
        Some([0, 1, 2, 2])
    );
    assert!(
        page.push(&image(1, EDGE, Content::Mask), BitmapFormat::Mask8)
            .is_none()
    );
    let mut pages = Vec::new();
    for _ in 0..PAGE_LIMIT.get() {
        assert!(pack(&mut pages, Some(image(EDGE, EDGE, Content::Mask)))?.is_some());
    }
    assert!(matches!(
        pack(&mut pages, Some(image(1, 1, Content::Mask))),
        Err(TextError::RasterBudget)
    ));
    Ok(())
}
