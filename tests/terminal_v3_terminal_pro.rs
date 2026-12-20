//! V3 tests for Terminal 2.0: PtyTransport/SIGWINCH abstraction, programming ligature detection,
//! Sixel decoding, minimumContrastRatio adjustment, BroadcastInputGroup, 20-line live-region cap,
//! search UI navigation, and SSH reconnect state machine.

use apex::terminal::{
    BroadcastInputGroup, LigatureDetector, MockPtySession, PtySize, PtyTransport, SshSessionModel,
    SshState, TerminalLiveFeed, TerminalSearchUi, decode_sixel_header, ensure_minimum_contrast,
};

#[test]
fn terminal_2_0_pty_ligatures_sixel_contrast_broadcast_live_cap_and_ssh_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. PTY 抽象与 SIGWINCH 尺寸变更通知。
    let mut pty = MockPtySession::spawn("bash", PtySize::new(24, 80));
    pty.resize(PtySize::new(40, 120))?;
    assert_eq!(pty.size(), PtySize::new(40, 120));
    assert_eq!(pty.sigwinch_count(), 1);
    pty.write_all(b"ls\n")?;
    assert_eq!(pty.drain_written(), b"ls\n");

    // 2. 编程连字识别（->, =>, !=, ===, ::）。
    let ligs = LigatureDetector::detect_runs("a -> b => c != d === e");
    assert_eq!(ligs.len(), 4);

    // 3. Sixel 图像头解析。
    let sixel =
        decode_sixel_header("\x1bPq\"1;1;64;32#0;2;100;0;0~-\x1b\\").ok_or("sixel header")?;
    assert_eq!(sixel.width(), 64);
    assert_eq!(sixel.height(), 32);

    // 4. 最小对比度校正（minimumContrastRatio >= 4.5）。
    let adjusted = ensure_minimum_contrast(0x3333_33FF, 0x161B_22FF, 4.5);
    assert_ne!(adjusted, 0x3333_33FF);

    // 5. 多 pane 广播输入 + 20 行屏幕阅读器播报上限 + 搜索 UI 导航 + SSH 重连状态机。
    let mut bcast = BroadcastInputGroup::new();
    bcast.add_pane("p1");
    bcast.add_pane("p2");
    bcast.broadcast(b"uptime\n");
    assert_eq!(bcast.drain_pane("p1"), b"uptime\n");
    assert_eq!(bcast.drain_pane("p2"), b"uptime\n");

    let mut feed = TerminalLiveFeed::new(20);
    for i in 0..35 {
        feed.push_line(format!("output line {i}"));
    }
    assert_eq!(feed.take_batch().len(), 20);

    let mut search = TerminalSearchUi::new();
    search.set_matches(vec![(1, 0), (5, 4), (9, 2)]);
    search.next();
    assert_eq!(search.current(), Some((5, 4)));

    let mut ssh = SshSessionModel::new("dev.example.com", 22, "nianliu");
    ssh.add_port_forward(8080, 80);
    ssh.connect();
    assert_eq!(ssh.state(), SshState::Connected);
    ssh.on_disconnect();
    assert_eq!(ssh.state(), SshState::Reconnecting);
    ssh.connect();
    assert_eq!(ssh.state(), SshState::Connected);
    Ok(())
}
