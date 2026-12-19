//! Overlay placement must use the original size and gap on every viewport change.

use apex::components::{OverlayEntry, OverlayKind, OverlayRequest, OverlayRoot, Placement};
use apex::core::Rect;

#[test]
fn anchored_overlay_restores_requested_size_and_gap_after_expansion()
-> Result<(), Box<dyn std::error::Error>> {
    let small = Rect::from_xywh(0.0, 0.0, 40.0, 40.0).ok_or("small viewport")?;
    let large = Rect::from_xywh(0.0, 0.0, 200.0, 100.0).ok_or("large viewport")?;
    let anchor = Rect::from_xywh(10.0, 10.0, 10.0, 10.0).ok_or("anchor")?;
    let mut root = OverlayRoot::default();
    let id = root.push(
        OverlayRequest::new(OverlayKind::Popover, "Details", (60.0, 20.0))
            .anchor(anchor)
            .placement(Placement::BottomStart)
            .margin(12.0),
        small,
    );
    let rect = |root: &OverlayRoot| root.get(id).map(OverlayEntry::rect).map(Rect::edges);
    let clipped = Some([0.0, 20.0, 40.0, 40.0]);
    assert_eq!(rect(&root), clipped);
    root.relayout(large);
    assert_eq!(rect(&root), Some([10.0, 32.0, 70.0, 52.0]));
    root.relayout(small);
    assert_eq!(rect(&root), clipped);
    Ok(())
}
