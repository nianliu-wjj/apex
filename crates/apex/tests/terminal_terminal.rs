//! Tests for 12-byte Cell layout, VT/ANSI parsing, bounded scrollback, alt screen, dirty rows, and input codecs.

use apex::terminal::{
    Cell, CellFlags, ExtendedCell, MouseButtonCode, TerminalKey, TerminalModel, encode_key,
    encode_mouse_sgr,
};

#[test]
fn cell_is_exact_12_bytes_and_handles_sparse_extended_table() {
    assert_eq!(std::mem::size_of::<Cell>(), 12);
    let mut term = TerminalModel::new(4, 20, 8);
    term.feed(b"\x1b]0;motty-shell\x07\x1b[1;32mHello\x1b[0m World\r\n\xE4\xB8\xAD\xE6\x96\x87");

    assert_eq!(term.title(), "motty-shell");
    assert_eq!(term.active_grid().row_text(0), "Hello World");
    assert_eq!(term.active_grid().row_text(1), "中文");

    let first = term.active_grid().cell(0, 0);
    assert!(first.is_some());
    if let Some(cell) = first {
        assert_eq!(cell.ch(), 'H');
        assert!(cell.flags().contains(CellFlags::BOLD));
    }
    assert_eq!(term.active_grid().cell(1, 0).map(Cell::width), Some(2));
    assert_eq!(term.active_grid().cell(1, 1).map(Cell::width), Some(0));

    term.active_grid_mut().set_extended(
        0,
        0,
        ExtendedCell::new("H\u{0301}", Some("https://apex.dev".into())),
    );
    assert_eq!(
        term.active_grid()
            .extended(0, 0)
            .map(ExtendedCell::grapheme),
        Some("H\u{0301}")
    );
}

#[test]
fn scrollback_is_bounded_alt_screen_has_zero_scrollback_and_dirty_rows_coalesce() {
    let mut term = TerminalModel::new(3, 10, 4);
    let _ = term.active_grid_mut().take_dirty_rows();

    for idx in 0..10 {
        term.feed(format!("line{idx}\r\n").as_bytes());
    }
    assert_eq!(term.active_grid().scrollback_len(), 4);
    assert_eq!(term.active_grid_mut().take_dirty_rows(), Some((0, 2)));
    assert_eq!(term.active_grid_mut().take_dirty_rows(), None);

    // Switch to alt buffer (`CSI ?1049h`), verify zero scrollback and restoration on exit.
    term.feed(b"\x1b[?1049hALT\r\n1\r\n2\r\n3\r\n4");
    assert!(term.is_alt_screen());
    assert_eq!(term.active_grid().scrollback_len(), 0);

    term.feed(b"\x1b[?1049l");
    assert!(!term.is_alt_screen());
    assert_eq!(term.active_grid().scrollback_len(), 4);
}

#[test]
fn input_codecs_and_ime_overlay_operate_independently() {
    assert_eq!(
        encode_key(TerminalKey::Char('c'), true, false, false),
        vec![3]
    );
    assert_eq!(encode_key(TerminalKey::Up, false, false, false), b"\x1b[A");
    assert_eq!(encode_key(TerminalKey::Up, false, false, true), b"\x1bOA");
    assert_eq!(
        encode_mouse_sgr(MouseButtonCode::Left, 12, 5, true),
        b"\x1b[<0;12;5M"
    );

    let mut term = TerminalModel::new(4, 10, 4);
    term.feed(b"abc");
    term.set_ime_preedit(Some(String::from("拼")));
    assert_eq!(
        term.ime_overlay().map(|o| (o.row(), o.col(), o.preedit())),
        Some((0, 3, "拼"))
    );
    assert_eq!(term.active_grid().row_text(0), "abc");
}

#[test]
fn scroll_preserves_extended_cells_stable_line_ids_search_osc8_osc52_images_and_pump_budget() {
    use std::time::Duration;

    use apex::terminal::{BufferLineId, TerminalPump};

    let mut term = TerminalModel::new(3, 40, 8);
    // 1. 写入带 OSC 8 超链接与 OSC 52 剪贴板（"SGVsbG8=" = "Hello"）的终端流。
    term.feed(b"first line\r\n");
    term.feed(b"\x1b]8;;https://apex.dev\x07ApexLink\x1b]8;;\x07\r\n");
    term.feed(b"\x1b]52;c;SGVsbG8=\x07");

    let link_line_id: BufferLineId = term
        .active_grid()
        .line_id(1)
        .unwrap_or(BufferLineId::new(0));
    assert!(link_line_id.raw() > 0);
    // 在第 1 行锚定一张图片，并确认滚屏后 extended 旁表和图片锚点都随稳定行 ID 正确保留。
    let anchor_id = term.attach_image_at_cursor(42, 4, 2);
    assert!(anchor_id > 0);

    // 触发一次滚屏：原第 1 行上移至第 0 行，其 OSC 8 extended 数据不得丢失！
    term.feed(b"third\r\nfourth");
    assert_eq!(term.active_grid().row_for_line_id(link_line_id), Some(0));
    assert_eq!(
        term.active_grid()
            .extended(0, 0)
            .and_then(|e| e.hyperlink()),
        Some("https://apex.dev")
    );
    assert_eq!(term.active_grid().image_anchors().len(), 1);
    assert_eq!(term.take_clipboard_writes(), vec!["Hello"]);

    // 2. 全文搜索覆盖回滚历史与当前视口。
    let hits = term.active_grid().search("apexlink", false);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line_id(), link_line_id);
    assert_eq!(hits[0].col_start(), 0);
    assert_eq!(hits[0].col_end(), 8);

    // 3. 有界输出队列 + 时间预算泵送。
    let mut pump = TerminalPump::new(64);
    assert!(pump.push_bytes(b"\r\npump-1"));
    assert!(pump.push_bytes(b"\r\npump-2"));
    // 超出有界字节预算时背压拒绝并计数。
    assert!(!pump.push_bytes(&[b'x'; 128]));
    assert_eq!(pump.dropped_chunks(), 1);
    let stats = pump.pump(&mut term, Duration::from_millis(5));
    assert!(stats.chunks_processed() >= 2);
    assert_eq!(stats.remaining_chunks(), 0);
}
