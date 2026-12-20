//! Tests for Domain 7 (`apex-terminal`): combining grapheme read/write, DEC 2026 synchronized
//! frame batching, dynamic CSI/OSC handlers, semantic shell OSC 7/9/99/133/777/5522/7501,
//! dirty-row TerminalRenderer, smooth scroll + overview ruler, screen-reader semantics,
//! cursor-tracking IME overlay, PaneTree & sessions.json recovery, resize reflow & selection copy,
//! ControlGate with constant-time token, Kitty layered graphics, and 24-agent screen state detector.

use apex::terminal::{
    AgentState, AgentStateDetector, ControlGate, ControlRequest, KittyGraphicsStore,
    KittyImageLayer, OverviewRulerMarker, PaneSplitDir, PaneTree, RecordingTerminalRenderer,
    ShellPromptMarker, SmoothScrollViewport, TerminalAccessibilityBridge, TerminalModel,
    TerminalRenderer, TerminalSession, reflow_lines,
};

#[test]
fn combining_graphemes_dec2026_semantic_osc_and_custom_handlers_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut term = TerminalModel::new(6, 20, 64);

    // 1. 组合字符完整读写：'e' + U+0301 合并到同一单元格并完整读出。
    term.feed("caf\u{0065}\u{0301}".as_bytes());
    assert_eq!(term.active_grid().row_text(0), "cafe\u{0301}");
    assert!(term.active_grid().extended(0, 3).is_some());

    // 2. DEC 2026 同步更新合帧：开启期间抑制脏行提交，关闭时一次释放合并脏行。
    let _ = term.take_presentable_dirty_rows();
    term.feed(b"\x1b[?2026h");
    assert!(term.is_sync_update_active());
    term.feed(b"\r\nline1\r\nline2");
    assert!(term.take_presentable_dirty_rows().is_none());
    term.feed(b"\x1b[?2026l");
    assert!(!term.is_sync_update_active());
    let dirty = term.take_presentable_dirty_rows().ok_or("dirty range")?;
    assert!(dirty.0 <= 1 && dirty.1 >= 2);

    // 3. 语义 Shell 集成 OSC 7/133/9/99/777/7501/5522 与动态 OSC 处理器。
    term.feed(b"\x1b]7;file://host/workspace/apex\x07");
    assert_eq!(term.cwd(), Some("file://host/workspace/apex"));
    term.feed(b"\x1b]133;A\x07");
    term.feed(b"\x1b]133;D;0\x07");
    assert_eq!(term.last_exit_code(), Some(0));
    assert!(
        term.shell_markers()
            .contains(&ShellPromptMarker::PromptStart(2))
    );
    term.feed(b"\x1b]9;Build succeeded\x07");
    assert_eq!(term.take_notifications(), vec!["Build succeeded"]);
    term.feed(b"\x1b]7501;running:cargo test\x07");
    assert_eq!(term.program_status(), Some("running:cargo test"));

    let custom_seen = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen_flag = std::sync::Arc::clone(&custom_seen);
    term.register_osc_handler("9999", move |payload| {
        if payload == "ping" {
            seen_flag.store(true, std::sync::atomic::Ordering::Release);
        }
    });
    term.feed(b"\x1b]9999;ping\x07");
    assert!(custom_seen.load(std::sync::atomic::Ordering::Acquire));

    // 4. 光标跟随 IME 覆盖层自动同步行列与像素锚点。
    term.set_ime_preedit(Some(String::from("拼音")));
    term.feed(b"\x1b[4;7H");
    let overlay = term.ime_overlay().ok_or("ime overlay")?;
    assert_eq!(overlay.row(), 3);
    assert_eq!(overlay.col(), 6);
    assert_eq!(overlay.pixel_anchor(10.0, 20.0), [60.0, 60.0]);
    Ok(())
}

#[test]
fn dirty_row_renderer_smooth_scroll_a11y_and_reflow_selection_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut term = TerminalModel::new(10, 20, 64);
    term.feed(b"row0\r\nrow1\r\nrow2");
    let _ = term.active_grid_mut().take_dirty_rows();

    // 仅修改第 2 行，验证 TerminalRenderer 只重绘第 2 行（1 行而非整屏 10 行）。
    term.feed(b"\x1b[3;1Hupdated2");
    let dirty = term
        .active_grid_mut()
        .take_dirty_rows()
        .ok_or("dirty row")?;
    let mut renderer = RecordingTerminalRenderer::new(10, 20, 2.0);
    renderer.render_rows(term.active_grid(), dirty);
    assert_eq!(renderer.last_rendered_rows(), Some((2, 2)));
    assert_eq!(renderer.rendered_row_count(), 1);

    // 平滑滚动与 Overview Ruler 标记。
    let mut vp = SmoothScrollViewport::new(20.0);
    vp.set_scroll_pixels(30.0);
    assert_eq!(vp.first_visible_row(), 1);
    vp.add_marker(OverviewRulerMarker::new(2, "search"));
    assert_eq!(vp.markers().len(), 1);

    // 屏幕阅读器语义桥：播报焦点行、选区文本与命令退出码。
    let mut a11y = TerminalAccessibilityBridge::new();
    let line_announcement = a11y.describe_focused_row(term.active_grid(), 2, Some(0));
    assert!(line_announcement.contains("updated2"));
    assert!(line_announcement.contains("exit 0"));

    // 缩放 reflow 重排与跨行选区文本复制。
    let reflowed = reflow_lines(&["abcdefghij"], 4);
    assert_eq!(reflowed, vec!["abcd", "efgh", "ij"]);
    let selected = term.active_grid().select_text((0, 0), (1, 4));
    assert!(selected.contains("row0"));
    assert!(selected.contains("row1"));
    Ok(())
}

#[test]
fn pane_tree_sessions_control_gate_kitty_graphics_and_agent_detector_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. PaneTree <= 12 窗格分割 + sessions.json 恢复自动丢弃不存在目录。
    let existing = std::env::temp_dir();
    let missing = existing.join("apex_definitely_missing_dir_xyz_987654");
    let mut tree = PaneTree::new(TerminalSession::new(
        "s1",
        "shell",
        existing.to_string_lossy().as_ref(),
    ));
    let s2 = tree.split(
        "s1",
        PaneSplitDir::Horizontal,
        0.5,
        TerminalSession::new("s2", "shell", missing.to_string_lossy().as_ref()),
    )?;
    assert_eq!(s2, "s2");
    assert_eq!(tree.pane_count(), 2);

    let json = tree.to_sessions_json();
    let restored = PaneTree::restore_from_sessions_json(&json)?;
    assert_eq!(restored.pane_count(), 1);
    assert!(restored.session("s1").is_some());
    assert!(restored.session("s2").is_none());

    // 2. 可编排控制门：默认关闭拒绝；开启后恒时校验 token 支持 sessions/read/send/key。
    let mut gate = ControlGate::new("secret-token-0600");
    assert!(
        gate.handle("secret-token-0600", ControlRequest::ListSessions)
            .is_err()
    );
    gate.set_enabled(true);
    assert!(
        gate.handle("wrong-token", ControlRequest::ListSessions)
            .is_err()
    );
    gate.register_session("s1", "bash", "/tmp", "line A\nline B\nline C");
    let list = gate.handle("secret-token-0600", ControlRequest::ListSessions)?;
    assert!(list.contains("s1"));
    let read = gate.handle(
        "secret-token-0600",
        ControlRequest::Read {
            session: "s1".into(),
            lines: 2,
        },
    )?;
    assert!(read.contains("line B") && read.contains("line C"));
    let _ = gate.handle(
        "secret-token-0600",
        ControlRequest::Send {
            session: "s1".into(),
            text: "echo hi".into(),
        },
    )?;
    let _ = gate.handle(
        "secret-token-0600",
        ControlRequest::Key {
            session: "s1".into(),
            keys: vec!["enter".into(), "ctrl-c".into()],
        },
    )?;

    // 3. Kitty 三层图形协议 + 每 session 配额 + 一 tick 一帧动画 + 隐藏释放纹理。
    let mut kitty = KittyGraphicsStore::new(1024 * 1024);
    let img_id = kitty.place_image(KittyImageLayer::Under, 2048, 3, 50)?;
    assert_eq!(kitty.current_frame(img_id), Some(0));
    kitty.tick_animations(50);
    assert_eq!(kitty.current_frame(img_id), Some(1));
    kitty.set_pane_visible(false);
    assert_eq!(kitty.resident_gpu_bytes(), 0);

    // 4. 24 种 Agent 屏幕态声明式规则检测器 + explain 命中解释。
    let detector = AgentStateDetector::with_builtin_24();
    assert!(detector.agent_count() >= 24);
    let working = detector.detect_and_explain("claude", "Thinking... Running tool bash");
    assert_eq!(working.state(), AgentState::Working);
    assert!(!working.matched_rule().is_empty());
    let blocked = detector.detect_and_explain("claude", "Allow tool execution? [y/N]");
    assert_eq!(blocked.state(), AgentState::Blocked);
    let idle = detector.detect_and_explain("codex", "codex> ");
    assert_eq!(idle.state(), AgentState::Idle);
    Ok(())
}
