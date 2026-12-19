//! Packed Unicode cells, flags, width saturation, and optional extended metadata.
use apex::terminal::{Cell, CellFlags, ExtendedCell};

#[test]
fn packed_cells_preserve_values_and_clamp_width() {
    let flags = CellFlags::BOLD
        .union(CellFlags::ITALIC)
        .union(CellFlags::UNDERLINE)
        .union(CellFlags::INVERSE);
    let cell = Cell::from_char('界', 255, flags, 1, 2);
    assert_eq!((cell.ch(), cell.width(), cell.flags()), ('界', 2, flags));
    assert!(flags.contains(CellFlags::BOLD));
    assert!(!CellFlags::NONE.contains(CellFlags::BOLD));
    assert_eq!(CellFlags::from_bits(flags.bits()), flags);
    assert!(!cell.has_extended());
    assert!(cell.with_extended().has_extended());
    assert_eq!(Cell::default().ch(), ' ');
    for link in [None, Some(String::from("https://example.test"))] {
        let ext = ExtendedCell::new("e\u{301}", link.clone());
        assert_eq!(ext.grapheme(), "e\u{301}");
        assert_eq!(ext.hyperlink(), link.as_deref());
    }
}
