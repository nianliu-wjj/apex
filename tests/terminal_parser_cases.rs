//! Cursor controls, SGR reset, malformed OSC, and split/invalid UTF-8 recovery.
use apex::terminal::{CellFlags, TerminalModel};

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

#[test]
fn indexed_and_true_color_sgr_survive_chunk_boundaries() -> Result<(), Box<dyn std::error::Error>> {
    let mut terminal = TerminalModel::new(1, 16, 0);
    for byte in b"\x1b[38;5;16;48;5;231mA\x1b[38:5:232;48:5:255mB\x1b[38;2;1;2;3;48:2::4:5:6mC\x1b[91;104mD\x1b[38:5:9;48:5:12mE\x1b[39;49mF\x1b[38:2:7:8:9;48:2:0:10:11:12mG" {
        terminal.feed(&[*byte]);
    }
    for (col, expected) in [
        (0x0000_00FF, 0xFFFF_FFFF),
        (0x0808_08FF, 0xEEEE_EEFF),
        (0x0102_03FF, 0x0405_06FF),
        (0xFF7B_72FF, 0x79C0_FFFF),
        (0xFF7B_72FF, 0x79C0_FFFF),
        (0xE6ED_F3FF, 0x0D11_17FF),
        (0x0708_09FF, 0x0A0B_0CFF),
    ]
    .into_iter()
    .enumerate()
    {
        let cell = terminal.active_grid().cell(0, col).ok_or("missing cell")?;
        assert_eq!((*cell.fg(), *cell.bg()), expected);
        assert_eq!(cell.flags(), CellFlags::NONE);
    }
    Ok(())
}

#[test]
fn malformed_extended_sgr_does_not_apply_operands_as_styles()
-> Result<(), Box<dyn std::error::Error>> {
    let mut terminal = TerminalModel::new(1, 16, 0);
    terminal.feed(b"\x1b[31;42m\x1b[38;2;999;1;0;3mA\x1b[48;5;256;58;2;0;1;4mB\x1b[38:2:1:4:5:6;48:5:9:0mC\x1b[38;2;1;;4mD");
    terminal.feed(format!("\x1b[{};0mE", "1".repeat(257)).as_bytes());
    terminal.feed(b"\x1b[39;49mF");
    assert_eq!(terminal.active_grid().row_text(0), "ABCDEF");
    for col in 0..5 {
        let cell = terminal.active_grid().cell(0, col).ok_or("missing cell")?;
        assert_eq!((*cell.fg(), *cell.bg()), (0xF851_49FF, 0x3FB9_50FF));
        assert_eq!(cell.flags(), CellFlags::ITALIC);
    }
    let cell = terminal.active_grid().cell(0, 5).ok_or("missing cell")?;
    assert_eq!((*cell.fg(), *cell.bg()), (0xE6ED_F3FF, 0x0D11_17FF));
    Ok(())
}

#[test]
fn delayed_wrap_preserves_last_column_and_respects_cursor_commands() {
    let mut model = TerminalModel::new(3, 3, 3);
    model.feed(b"abc");
    assert_eq!(model.cursor(), (0, 2));
    assert_eq!(model.active_grid().row_text(0), "abc");
    assert_eq!(model.active_grid().row_text(1), "");
    model.feed(b"\x1b[31m\x1b[?1049hALT\x1b[?1049ld");
    assert_eq!(model.active_grid().row_text(0), "abc");
    assert_eq!(model.active_grid().row_text(1), "d");
    model.feed("界".as_bytes());
    assert_eq!(model.active_grid().row_text(1), "d界");
    model.feed(b"\x1b[1;1HX");
    assert_eq!(model.active_grid().row_text(0), "Xbc");
    model.feed(b"\x1b[2;1Hyz");
    model.feed("中".as_bytes());
    assert_eq!(model.active_grid().row_text(1), "yz");
    assert_eq!(model.active_grid().row_text(2), "中");

    let mut narrow = TerminalModel::new(2, 1, 1);
    narrow.feed("界字".as_bytes());
    assert_eq!(narrow.active_grid().row_text(0), "界");
    assert_eq!(narrow.active_grid().row_text(1), "字");
}

fn screen(model: &TerminalModel) -> Vec<String> {
    let grid = model.active_grid();
    (0..grid.rows()).map(|row| grid.row_text(row)).collect()
}

#[test]
fn margins_insert_delete_and_index_keep_outside_rows_and_metadata() {
    let mut term = TerminalModel::new(5, 6, 1);
    term.feed(b"top\r\nB\r\n\x1b]8;;https://example.org\x07C\x1b]8;;\x07\r\nD\r\nend");
    term.feed(b"\x1b[3d\x1b[G");
    term.attach_image_at_cursor(17, 1, 1);
    let c = term.active_grid().line_id(2);
    term.feed(b"\x1b[2;4r");
    assert_eq!(term.cursor(), (0, 0));
    assert_eq!(term.take_presentable_dirty_rows(), Some((0, 4)));
    term.feed(b"\x1b[0L\x1b[4;2r");
    assert_eq!(term.take_presentable_dirty_rows(), None);

    term.feed(b"\x1b[2d\x1b[2G\x1b[42m\x1b[0L");
    assert_eq!(term.cursor(), (1, 1));
    assert_eq!(screen(&term), ["top", "", "B", "C", "end"]);
    assert_eq!(term.take_presentable_dirty_rows(), Some((1, 3)));
    assert_eq!(term.active_grid().line_id(3), c);
    assert_eq!(
        term.active_grid().cell(1, 0).map(|cell| *cell.bg()),
        Some(0x3FB9_50FF)
    );
    assert_eq!(
        term.active_grid()
            .extended(3, 0)
            .and_then(|ext| ext.hyperlink()),
        Some("https://example.org")
    );
    assert_eq!(term.active_grid().image_anchors().len(), 1);

    term.feed(b"\x1b[4d\x1bD");
    assert_eq!(screen(&term), ["top", "B", "C", "", "end"]);
    assert_eq!(term.take_presentable_dirty_rows(), Some((1, 3)));
    assert_eq!(term.active_grid().scrollback_len(), 0);
    term.feed(b"\x1b[2d\x1bM\x1b[M");
    assert_eq!(screen(&term), ["top", "B", "C", "", "end"]);
    assert_eq!(term.active_grid().line_id(2), c);
    assert_eq!(term.active_grid().image_anchors().len(), 1);

    term.feed(b"\x1b[r\x1b[5d\n\n");
    assert_eq!(term.active_grid().scrollback_len(), 1);
    assert_eq!(term.active_grid().line_id(0), c);
    assert_eq!(term.active_grid().image_anchors().len(), 1);
    term.feed(b"\n");
    assert_eq!(term.active_grid().scrollback_line_id(0), c);
    assert_eq!(term.active_grid().image_anchors().len(), 1);
    term.feed(b"\n");
    assert!(term.active_grid().image_anchors().is_empty());
}

#[test]
fn erase_modes_preserve_cursor_and_clear_both_halves_of_wide_cells() {
    let mut term = TerminalModel::new(3, 6, 0);
    term.feed("a界d\r\nb中x\r\nc字z".as_bytes());
    assert_eq!(term.take_presentable_dirty_rows(), Some((0, 2)));
    term.feed(b"\x1b[2;2H\x1b[41m\x1b[1J");
    assert_eq!(term.cursor(), (1, 1));
    assert_eq!(screen(&term), ["", "   x", "c字z"]);
    assert_eq!(term.take_presentable_dirty_rows(), Some((0, 1)));
    assert_eq!(
        term.active_grid().cell(1, 2).map(|cell| *cell.bg()),
        Some(0xF851_49FF)
    );

    term.feed(b"\x1b[3;3H\x1b[1K");
    assert_eq!(screen(&term), ["", "   x", "   z"]);
    assert_eq!(term.take_presentable_dirty_rows(), Some((2, 2)));
    term.feed(b"\x1b[39:0J\x1b[9K");
    assert_eq!(term.take_presentable_dirty_rows(), None);
    term.feed(b"\x1b[2;4H\x1b[0J");
    assert_eq!(screen(&term), ["", "", ""]);
    assert_eq!(term.take_presentable_dirty_rows(), Some((1, 2)));
    term.feed(b"x\x1b[2K");
    assert_eq!(term.active_grid().row_text(1), "");
    term.feed(b"\x1b[;5H");
    assert_eq!(term.cursor(), (0, 4));
}

#[test]
fn alternate_screen_resets_its_margins_and_invalidates_the_restored_view() {
    let mut term = TerminalModel::new(4, 3, 1);
    term.feed(b"head\x1b[2;3r\x1b[3dxyz");
    assert_eq!(term.take_presentable_dirty_rows(), Some((0, 3)));
    term.feed(b"\x1b[?1049h\x1b[3dALT!");
    assert_eq!(term.cursor(), (3, 1));
    assert_eq!(term.take_presentable_dirty_rows(), Some((0, 3)));
    term.feed(b"\x1b[?1049l");
    assert_eq!(term.cursor(), (2, 2));
    assert_eq!(term.take_presentable_dirty_rows(), Some((0, 3)));
    term.feed(b"!");
    assert_eq!(screen(&term), ["hea", "xyz", "!", ""]);
    assert_eq!(term.take_presentable_dirty_rows(), Some((1, 2)));
    assert_eq!(term.active_grid().scrollback_len(), 0);

    let mut single = TerminalModel::new(1, 3, 0);
    single.feed(b"abc\x1b[r\n\x1b[2G*\x1b[999M");
    assert_eq!(single.cursor(), (0, 2));
    assert_eq!(screen(&single), [""]);
    assert_eq!(single.active_grid().scrollback_len(), 0);
}
