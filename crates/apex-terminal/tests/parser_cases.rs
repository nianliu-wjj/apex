//! Cursor controls, SGR reset, malformed OSC, and split/invalid UTF-8 recovery.
use apex_terminal::{CellFlags, TerminalModel};

#[test]
fn extreme_relative_cursor_moves_clamp_from_nonzero_positions() {
    for (command, expected) in [('B', (2, 1)), ('C', (1, 3))] {
        let mut model = TerminalModel::new(3, 4, 0);
        model.feed(b"\x1b[2;2H");
        assert_eq!(model.cursor(), (1, 1));

        let movement = format!("\x1b[{}{command}", usize::MAX);
        model.feed(movement.as_bytes());
        assert_eq!(model.cursor(), expected);
        model.feed(movement.as_bytes());
        assert_eq!(model.cursor(), expected);
    }
}

#[test]
fn cursor_controls_and_sgr_cover_all_supported_commands() -> Result<(), Box<dyn std::error::Error>>
{
    let mut model = TerminalModel::new(3, 16, 2);
    model.feed(b"\x1b[99;99H\x1b[99A\x1b[99D");
    assert_eq!(model.cursor(), (0, 0));
    model.feed(b"\x1b[B\x1b[C");
    assert_eq!(model.cursor(), (1, 1));
    model.feed(b"\x1b[2;4f\x08\t");
    assert_eq!(model.cursor(), (1, 8));
    model.feed(b"\r\x01\x1bX\x1b[?1h\x1b[?1049x\x1b[Q");
    assert_eq!(model.cursor(), (1, 0));
    model.feed(b"\x1b[1;3;4;7;31;42;999mX");
    let cell = model.active_grid().cell(1, 0).ok_or("cell")?;
    for flag in [
        CellFlags::BOLD,
        CellFlags::ITALIC,
        CellFlags::UNDERLINE,
        CellFlags::INVERSE,
    ] {
        assert!(cell.flags().contains(flag));
    }
    model.feed(b"\x1b[39;49mY\x1b[mZ\x1b[0mW");
    assert_eq!(
        model.active_grid().cell(1, 2).ok_or("cell")?.flags(),
        CellFlags::NONE
    );
    model.feed(b"\r\x1b[K\x1b[J");
    assert_eq!(model.active_grid().row_text(1), "");
    model.feed(b"abc\x1b[2J");
    assert_eq!(model.active_grid().row_text(1), "");
    Ok(())
}

#[test]
fn malformed_osc_and_split_utf8_recover() {
    let mut model = TerminalModel::new(3, 30, 1);
    model.feed(&[0xff]);
    for byte in "界".as_bytes() {
        model.feed(&[*byte]);
    }
    assert_eq!(model.active_grid().row_text(0), "�界");
    model.feed(b"\x1b]broken\x07\x1b]999;ignored\x07\x1b]2;title\x07");
    assert_eq!(model.title(), "title");
    model.feed(b"\x1b]52;broken\x07\x1b]52;c;!\x07\x1b]52;c;/w==\x07");
    assert!(model.take_clipboard_writes().is_empty());
    model.feed(b"\x1b]52;c;SGVsbG8=\x07");
    assert_eq!(model.take_clipboard_writes(), vec!["Hello"]);
    model.feed(b"\x1b]8;broken\x07\x1b]8;;javascript:bad\x07x");
    assert!(model.active_grid().extended(0, 3).is_none());
    model.set_ime_preedit(Some(String::new()));
    assert!(model.ime_overlay().is_none());
    model.set_ime_preedit(Some(String::from("中")));
    assert!(model.ime_overlay().is_some());
    model.set_ime_preedit(None);
    assert!(model.ime_overlay().is_none());
    assert!(model.attach_image_at_cursor(1, 0, 0) > 0);
    model.feed(b"\x1b[?1049h");
    assert!(model.is_alt_screen());
    model.feed(b"\x1b[?1049l");
    assert!(!model.is_alt_screen());
}
