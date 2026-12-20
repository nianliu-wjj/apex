//! Tests for Domain 6 (`apex-editor`): disk-backed LargeText, BOM/EOL preservation, SharedDoc
//! linked views, folding/bookmarks/minimap/multi-selection paste, atomic multi-file CAS,
//! data-driven multi-language DFA lexer, async LSP revision pipeline, standalone Vim engine,
//! and ProseMirror-style RichSchema + reversible Step JSON + Mapping + collaborative rebase.

use apex::editor::{
    BidiCaretPos, BidiSticky, FoldRange, FoldState, LanguageDef, LargeText, LspPipeline,
    LspPosition, MinimapProjection, MultiFileCasTransaction, NodeSpec, RichDecoration, RichNode,
    RichSchema, RichStep, SchemaError, SharedDoc, SyntaxRegistry, VimEngine, VimMode,
    decode_with_format, encode_with_format, lsp_utf16_to_utf8, multi_selection_paste, rebase_steps,
    utf8_to_lsp_utf16,
};

#[test]
fn large_text_format_fidelity_shared_doc_folding_paste_and_cas_work()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. BOM / CRLF / 尾换行保真往返。
    let raw = b"\xEF\xBB\xBFline1\r\nline2\r\n";
    let (lf_text, meta) = decode_with_format(raw);
    assert!(meta.has_bom());
    assert!(meta.trailing_newline());
    assert_eq!(lf_text, "line1\nline2\n");
    assert_eq!(encode_with_format(&lf_text, meta), raw);

    // 2. 磁盘背衬 LargeText 分段行索引随机读。
    let tmp = std::env::temp_dir().join("apex_large_text_test.txt");
    let mut content = String::new();
    for i in 0..500 {
        content.push_str(&format!("row-{i:04}: payload\n"));
    }
    std::fs::write(&tmp, &content)?;
    let mut large = LargeText::open(&tmp)?;
    assert_eq!(large.line_count(), 500);
    assert_eq!(large.read_line(0)?, "row-0000: payload");
    assert_eq!(large.read_line(499)?, "row-0499: payload");
    let _ = std::fs::remove_file(&tmp);

    // 3. 单 Doc 多视图共享历史且光标独立。
    let mut shared = SharedDoc::new("hello world");
    let v1 = shared.attach_view(0);
    let v2 = shared.attach_view(11);
    shared.insert_from_view(v1, "apex ")?;
    assert_eq!(shared.text(), "apex hello world");
    // v2 选区随前部插入自动向右偏移 5 字节。
    assert_eq!(shared.view_cursor(v2), Some(16));

    // 4. 代码折叠行映射 + 小地图采样 + 多选区按行粘贴。
    let mut folds = FoldState::new();
    folds.toggle_fold(FoldRange::new(2, 5));
    assert_eq!(folds.visible_to_doc_line(2), 2);
    assert_eq!(folds.visible_to_doc_line(3), 6);

    let minimap = MinimapProjection::sample("fn a() {}\n    let x = 1;\n", 10);
    assert_eq!(minimap.line_densities().len(), 2);

    let pasted = multi_selection_paste("a b c", &[0..1, 2..3, 4..5], "X\nY\nZ")?;
    assert_eq!(pasted, "X Y Z");

    // 5. 原子多文件两阶段 CAS：第二文件校验失败必须逆序回滚第一文件。
    let f1 = std::env::temp_dir().join("apex_cas_1.txt");
    let f2 = std::env::temp_dir().join("apex_cas_2.txt");
    std::fs::write(&f1, "orig-1")?;
    std::fs::write(&f2, "orig-2")?;
    let mut tx = MultiFileCasTransaction::new();
    tx.stage(&f1, b"orig-1", b"new-1")?;
    tx.stage(&f2, b"WRONG-EXPECTED", b"new-2")?;
    assert!(tx.commit(|_| Ok(())).is_err());
    assert_eq!(std::fs::read_to_string(&f1)?, "orig-1");
    assert_eq!(std::fs::read_to_string(&f2)?, "orig-2");
    let _ = std::fs::remove_file(&f1);
    let _ = std::fs::remove_file(&f2);
    Ok(())
}

#[test]
fn dfa_lexer_lsp_pipeline_vim_engine_and_bidi_caret_work() -> Result<(), Box<dyn std::error::Error>>
{
    // 1. 数据驱动多语言 DFA 词法器：跨行块注释状态稳定且支持每帧预算。
    let mut registry = SyntaxRegistry::with_builtins();
    registry.register(LanguageDef::new(
        "custom",
        &["rule", "end"],
        "//",
        "/*",
        "*/",
    ));
    let lines = ["/* start", "still comment", "*/ rule x"];
    let (tokens, done) = registry.highlight_budgeted("custom", &lines, 0, 4000)?;
    assert!(done);
    assert_eq!(tokens.len(), 3);
    assert!(tokens[1].iter().all(|t| t.kind() == "comment"));

    // 2. LSP 异步请求管线：过期 revision 丢弃 + UTF-16 换算 + 诊断合并。
    let mut lsp = LspPipeline::new();
    let req_old = lsp.send_request("file:///a.rs", 1, "textDocument/hover");
    lsp.advance_doc_revision("file:///a.rs", 2);
    assert!(!lsp.complete_response(req_old, "stale hover"));
    let req_cur = lsp.send_request("file:///a.rs", 2, "textDocument/completion");
    assert!(lsp.complete_response(req_cur, "fn main()"));
    assert_eq!(lsp.take_ready_responses().len(), 1);
    // "a🚀b"：🚀 在 UTF-8 中占 4 字节（偏移 1..5），UTF-16 占 2 码元（列 1..3）。
    assert_eq!(utf8_to_lsp_utf16("a🚀b", 5), 3);
    assert_eq!(lsp_utf16_to_utf8("a🚀b", 3), 5);
    let _pos = LspPosition::new(0, 3);

    // 3. 独立跨宿主 Vim 命令引擎：模式切换、计数动作、寄存器与宏录制回放。
    let mut vim = VimEngine::new();
    assert_eq!(vim.mode(), VimMode::Normal);
    vim.feed_key('3');
    vim.feed_key('j');
    assert_eq!(vim.take_commands(), vec!["move_down:3"]);
    vim.start_macro('a');
    vim.feed_key('d');
    vim.feed_key('d');
    vim.stop_macro();
    let _ = vim.take_commands();
    vim.replay_macro('a');
    assert_eq!(vim.take_commands(), vec!["delete_line:1"]);

    let bidi = BidiCaretPos::new(4, 32.0, 48.0, BidiSticky::After);
    assert_eq!(bidi.primary_visual_x(), 32.0);
    Ok(())
}

#[test]
fn rich_doc_schema_step_json_mapping_and_collab_rebase_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut schema = RichSchema::new();
    schema.define_node(NodeSpec::new("doc", &["paragraph", "heading"], true));
    schema.define_node(NodeSpec::new("paragraph", &["text"], false));
    schema.define_node(NodeSpec::new("text", &[], false));

    let p = RichNode::create_checked(&schema, "paragraph", vec![RichNode::text("hello world")])?;
    let doc = RichNode::create_checked(&schema, "doc", vec![p])?;
    assert_eq!(doc.kind(), "doc");

    // 非法子节点（doc 下直接塞 text）必须被 schema 拒绝。
    let bad = RichNode::create_checked(&schema, "doc", vec![RichNode::text("illegal")]);
    assert!(matches!(bad, Err(SchemaError::InvalidChild { .. })));

    // Step 可逆 + JSON 序列化往返 + 协同 rebase + 装饰映射。
    let local = RichStep::replace_text(6, 11, "apex");
    let json = local.to_json();
    let decoded = RichStep::from_json(&json)?;
    assert_eq!(decoded, local);

    let remote = RichStep::replace_text(0, 0, ">>> ");
    let rebased = rebase_steps(&[local], std::slice::from_ref(&remote));
    assert_eq!(rebased[0].from(), 10);
    assert_eq!(rebased[0].to(), 15);

    let deco = RichDecoration::new(6, 11, "search").map(&remote.step_map());
    assert_eq!(deco.from(), 10);
    assert_eq!(deco.to(), 15);
    Ok(())
}
