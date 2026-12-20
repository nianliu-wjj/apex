//! All overlay kinds, anchor placements, stack policies, and relayout.

use apex::components::{
    Element, OverlayKind, OverlayRequest, OverlayRoot, Placement, compute_overlay_rect,
    overlay_surface,
};
use apex::core::{Point, Rect};

#[test]
fn every_placement_aligns_to_its_anchor() -> Result<(), Box<dyn std::error::Error>> {
    let viewport = Rect::from_xywh(0.0, 0.0, 400.0, 300.0).ok_or("viewport")?;
    let anchor = Rect::from_xywh(150.0, 100.0, 40.0, 20.0).ok_or("anchor")?;
    for (placement, x, y) in [
        (Placement::Top, 130.0, 64.0),
        (Placement::TopStart, 150.0, 64.0),
        (Placement::TopEnd, 110.0, 64.0),
        (Placement::Bottom, 130.0, 126.0),
        (Placement::BottomStart, 150.0, 126.0),
        (Placement::BottomEnd, 110.0, 126.0),
        (Placement::Left, 64.0, 95.0),
        (Placement::Right, 196.0, 95.0),
    ] {
        assert_eq!(
            compute_overlay_rect(
                OverlayKind::Popover,
                Some(anchor),
                (80.0, 30.0),
                viewport,
                placement,
                6.0
            )
            .edges(),
            [x, y, x + 80.0, y + 30.0]
        );
    }
    for (kind, x, y) in [
        (OverlayKind::Dialog, 160.0, 135.0),
        (OverlayKind::AlertDialog, 160.0, 135.0),
        (OverlayKind::Drawer, 320.0, 0.0),
        (OverlayKind::Sheet, 160.0, 270.0),
        (OverlayKind::Toast, 314.0, 264.0),
        (OverlayKind::Tooltip, 160.0, 135.0),
    ] {
        assert_eq!(
            compute_overlay_rect(
                kind,
                None,
                (80.0, 30.0),
                viewport,
                Placement::default(),
                6.0
            )
            .edges(),
            [x, y, x + 80.0, y + 30.0]
        );
    }
    Ok(())
}

#[test]
fn collisions_flip_or_clamp_and_overlay_defaults_are_consistent()
-> Result<(), Box<dyn std::error::Error>> {
    let viewport = Rect::from_xywh(10.0, 20.0, 100.0, 80.0).ok_or("viewport")?;
    for placement in [
        Placement::Top,
        Placement::TopStart,
        Placement::TopEnd,
        Placement::Bottom,
        Placement::BottomStart,
        Placement::BottomEnd,
        Placement::Left,
        Placement::Right,
    ] {
        for (x, y) in [(10.0, 20.0), (100.0, 90.0), (50.0, 50.0)] {
            let anchor = Rect::from_xywh(x, y, 10.0, 10.0).ok_or("anchor")?;
            let [l, t, r, b] = compute_overlay_rect(
                OverlayKind::Popover,
                Some(anchor),
                (40.0, 30.0),
                viewport,
                placement,
                -1.0,
            )
            .edges();
            assert!(l >= 10.0 && t >= 20.0 && r <= 110.0 && b <= 100.0);
        }
    }
    assert_eq!(
        compute_overlay_rect(
            OverlayKind::Dialog,
            None,
            (1000.0, 1000.0),
            viewport,
            Placement::Top,
            0.0
        ),
        viewport
    );
    let mut root = OverlayRoot::default();
    assert_eq!(root.handle_escape(), None);
    assert_eq!(root.handle_outside_click(Point::new(0.0, 0.0)), None);
    for kind in [
        OverlayKind::Popover,
        OverlayKind::Dialog,
        OverlayKind::Sheet,
        OverlayKind::Drawer,
        OverlayKind::AlertDialog,
        OverlayKind::DropdownMenu,
        OverlayKind::ContextMenu,
        OverlayKind::MenuBar,
        OverlayKind::Toast,
        OverlayKind::Tooltip,
    ] {
        let id = root.push(OverlayRequest::new(kind, "title", (40.0, 30.0)), viewport);
        let entry = root.get(id).ok_or("entry")?;
        assert_eq!(entry.kind(), kind);
        assert_eq!(entry.title(), "title");
        assert_eq!(entry.id().raw(), id.raw());
        assert_eq!(entry.anchor(), None);
        assert_eq!(entry.placement(), Placement::BottomStart);
        let modal = matches!(
            kind,
            OverlayKind::Dialog
                | OverlayKind::Sheet
                | OverlayKind::Drawer
                | OverlayKind::AlertDialog
        );
        assert_eq!(entry.focus_trap(), modal);
        assert_eq!(entry.scroll_lock(), modal);
        let dismissible = !matches!(kind, OverlayKind::AlertDialog | OverlayKind::Toast);
        assert_eq!(entry.dismiss_on_outside(), dismissible);
        assert_eq!(entry.dismiss_on_escape(), dismissible);
        let [l, t, _, _] = entry.rect().edges();
        assert!(entry.contains(Point::new(f64::from(l), f64::from(t))));
        assert_eq!(
            root.top_at(Point::new(f64::from(l), f64::from(t))),
            Some(id)
        );
        let _view = overlay_surface(entry, Element::text("body"), None::<fn()>);
        assert!(root.dismiss(id));
        assert!(!root.dismiss(id));
    }
    assert_eq!(root.top_at(Point::new(0.0, 0.0)), None);
    let id = root.push(
        OverlayRequest::new(OverlayKind::Toast, "custom", (20.0, 20.0))
            .focus_trap(true)
            .scroll_lock(true)
            .dismiss_on_escape(true)
            .dismiss_on_outside(true)
            .margin(0.0),
        viewport,
    );
    assert_eq!(root.active_focus_trap().map(|entry| entry.id()), Some(id));
    assert!(root.is_scroll_locked());
    assert_eq!(root.handle_outside_click(Point::new(0.0, 0.0)), Some(id));
    assert!(!root.is_scroll_locked());
    Ok(())
}
