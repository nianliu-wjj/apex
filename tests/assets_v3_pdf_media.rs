//! V3 tests for PdfViewModel (bounded page cache, zoom, text-layer hit selection, search,
//! outline) and MediaViewModel (play/pause/seek/volume/fullscreen playback state machine).

use apex::assets::{MediaPlaybackState, MediaViewModel, PdfPageTextSpan, PdfViewModel};
use apex::core::{Point, Rect};

#[test]
fn pdf_and_media_view_models_handle_caching_selection_and_playback()
-> Result<(), Box<dyn std::error::Error>> {
    let mut pdf = PdfViewModel::new(100, 8);
    let span_rect = Rect::from_xywh(10.0, 20.0, 120.0, 18.0).ok_or("span")?;
    pdf.register_page_text(0, vec![PdfPageTextSpan::new(span_rect, "Apex PDF Layer")]);
    pdf.set_zoom(1.5);
    assert_eq!(
        pdf.text_at(0, Point::new(40.0, 28.0)),
        Some("Apex PDF Layer")
    );
    for p in 0..20 {
        pdf.cache_rendered_page(p, 1024);
    }
    // 100 页滚动时页面栅格缓存严格不超过 8 页上限。
    assert!(pdf.cached_page_count() <= 8);
    assert_eq!(pdf.search_text("PDF"), vec![0]);

    let mut media = MediaViewModel::new(120_000);
    assert_eq!(media.state(), MediaPlaybackState::Paused);
    media.play();
    assert_eq!(media.state(), MediaPlaybackState::Playing);
    media.seek_ms(30_000);
    assert_eq!(media.position_ms(), 30_000);
    media.set_fullscreen(true);
    assert!(media.is_fullscreen());
    media.pause();
    assert_eq!(media.state(), MediaPlaybackState::Paused);
    Ok(())
}
