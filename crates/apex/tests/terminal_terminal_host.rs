//! NSH `nsh-platform-tui` 宿主层回归测试：色深探测与降级量化、画布渲染到 Grid、
//! 脏行增量写回、尺寸变更与键盘输入解码。

use apex::terminal::{
    ColorDepth, Grid, HostInput, HostKey, TerminalCanvas, TerminalHost, render_to_grid,
};

const FG: u32 = 0xE6ED_F3FF;
const BG: u32 = 0x0D11_17FF;

#[test]
fn color_depth_is_detected_from_terminal_environment() {
    assert_eq!(
        ColorDepth::detect(Some("xterm-256color"), Some("truecolor")),
        ColorDepth::TrueColor
    );
    assert_eq!(
        ColorDepth::detect(Some("xterm-256color"), Some("24bit")),
        ColorDepth::TrueColor
    );
    assert_eq!(
        ColorDepth::detect(Some("xterm-256color"), None),
        ColorDepth::Ansi256
    );
    assert_eq!(ColorDepth::detect(Some("xterm"), None), ColorDepth::Ansi16);
    assert_eq!(ColorDepth::detect(None, None), ColorDepth::Ansi16);
}

#[test]
fn quantization_is_deterministic_and_monotonic_across_depths() {
    let truecolor = 0x3CA05AFF; // r=0x3C, g=0xA0, b=0x5A
    // 真彩不改变通道。
    assert_eq!(ColorDepth::TrueColor.quantize(truecolor), truecolor);

    // 256 色把每个通道吸附到 6 级色阶之一。
    let ansi256 = ColorDepth::Ansi256.quantize(truecolor);
    let (r, g, b, a) = (
        (ansi256 >> 24) & 0xFF,
        (ansi256 >> 16) & 0xFF,
        (ansi256 >> 8) & 0xFF,
        ansi256 & 0xFF,
    );
    assert!([0, 95, 135, 175, 215, 255].contains(&r), "r={r}");
    assert!([0, 95, 135, 175, 215, 255].contains(&g), "g={g}");
    assert!([0, 95, 135, 175, 215, 255].contains(&b), "b={b}");
    // Alpha 不受影响。
    assert_eq!(a, 0xFF);

    // 16 色只保留 0 或 255。
    let ansi16 = ColorDepth::Ansi16.quantize(truecolor);
    for channel in [
        (ansi16 >> 24) & 0xFF,
        (ansi16 >> 16) & 0xFF,
        (ansi16 >> 8) & 0xFF,
    ] {
        assert!(channel == 0 || channel == 255, "channel={channel}");
    }

    // 量化是幂等的：对已量化结果再次量化不再变化。
    assert_eq!(ColorDepth::Ansi256.quantize(ansi256), ansi256);
    assert_eq!(ColorDepth::Ansi16.quantize(ansi16), ansi16);
}

#[test]
fn sgr_sequences_match_the_selected_depth() {
    let red = 0xFF0000FF;
    assert_eq!(ColorDepth::TrueColor.foreground_sgr(red), "38;2;255;0;0");
    // 256 色：纯红落在 16 + 36*5 = 196。
    assert_eq!(ColorDepth::Ansi256.foreground_sgr(red), "38;5;196");
    // 16 色：红 = 索引 4，前景 30+4 = 34。
    assert_eq!(ColorDepth::Ansi16.foreground_sgr(red), "34");
}

#[test]
fn canvas_writes_text_and_boxes_with_clipping() {
    let mut canvas = TerminalCanvas::new(4, 12, FG, BG, ColorDepth::TrueColor);
    assert_eq!(canvas.put_str(0, 0, "hello", FG, BG), 5);
    assert_eq!(canvas.row_text(0), "hello       ");

    // 越界写入被裁剪而不是 panic：从列 9 起只放得下 3 个字符（列 9..11）。
    assert_eq!(canvas.put_str(0, 9, "abcdef", FG, BG), 3);
    assert_eq!(canvas.row_text(0), "hello    abc");
    assert_eq!(canvas.put_str(9, 0, "ignored", FG, BG), 0);

    // 画框四角与边线。
    canvas.draw_box(1, 0, 3, 6, FG);
    assert_eq!(canvas.row_text(1), "┌────┐      ");
    assert_eq!(canvas.row_text(2), "│    │      ");
    assert_eq!(canvas.row_text(3), "└────┘      ");

    // 填充矩形。
    canvas.fill(3, 7, 1, 3, 0x000000FF);
    assert_eq!(canvas.cell(3, 7).map(|cell| cell.ch()), Some(' '));
}

#[test]
fn render_to_grid_writes_only_dirty_rows_and_clears_them() {
    let mut canvas = TerminalCanvas::new(3, 8, FG, BG, ColorDepth::TrueColor);
    let mut grid = Grid::new(3, 8, 100);
    canvas.put_str(0, 0, "top", FG, BG);

    // 首次提交写入全部脏行。
    assert_eq!(render_to_grid(&mut canvas, &mut grid), 3);
    assert!(!canvas.is_dirty());

    // 无改动时不再写回。
    assert_eq!(render_to_grid(&mut canvas, &mut grid), 0);

    // 只改一行时只写回该行。
    canvas.put_str(1, 0, "mid", FG, BG);
    assert_eq!(render_to_grid(&mut canvas, &mut grid), 1);
    assert!(!canvas.is_dirty());
}

#[test]
fn host_resizes_preserving_overlap_and_decodes_keys() {
    let mut host = TerminalHost::new(3, 10, FG, BG, ColorDepth::TrueColor);
    host.canvas_mut().put_str(0, 0, "abcdefghij", FG, BG);
    assert_eq!(host.canvas().row_text(0), "abcdefghij");

    // 缩小：保留左上角重叠区域。
    host.resize(2, 4);
    assert_eq!(host.canvas().rows(), 2);
    assert_eq!(host.canvas().cols(), 4);
    assert_eq!(host.canvas().row_text(0), "abcd");

    // 键盘解码。
    assert_eq!(
        host.decode_key(HostKey::Char('a'), false),
        HostInput::Bytes(vec![b'a'])
    );
    assert_eq!(
        host.decode_key(HostKey::Enter, false),
        HostInput::Bytes(vec![b'\r'])
    );
    assert_eq!(
        host.decode_key(HostKey::Up, false),
        HostInput::Bytes(b"\x1b[A".to_vec())
    );
    assert_eq!(
        host.decode_key(HostKey::Left, false),
        HostInput::Bytes(b"\x1b[D".to_vec())
    );
    // Ctrl+Q 退出；Ctrl+A 发 0x01。
    assert_eq!(host.decode_key(HostKey::Char('q'), true), HostInput::Quit);
    assert_eq!(
        host.decode_key(HostKey::Char('a'), true),
        HostInput::Bytes(vec![1])
    );
    // 非字母的 Ctrl 组合被忽略。
    assert_eq!(host.decode_key(HostKey::Up, true), HostInput::Ignored);
}

#[test]
fn depth_change_requantizes_existing_cells() {
    let mut host = TerminalHost::new(1, 2, FG, BG, ColorDepth::TrueColor);
    host.canvas_mut().put(0, 0, 'x', 1, 0xFF0000FF, BG);
    let before = host.canvas().cell(0, 0);
    assert!(before.is_some());

    host.set_depth(ColorDepth::Ansi16);
    assert_eq!(host.depth(), ColorDepth::Ansi16);
    let after = host.canvas().cell(0, 0).unwrap_or_else(|| unreachable!());
    // 字符保持不变，颜色被重新量化。
    assert_eq!(after.ch(), 'x');
    assert_eq!(*after.fg(), ColorDepth::Ansi16.quantize(0xFF0000FF));
}
