//! V3 tests for editor completion list, auto-indent & bracket matching, search/replace UI state,
//! large-file symbol index, rich HTML round-trip, keymap presets, and 15+ DFA languages.

use apex::editor::{
    CompletionItem, CompletionKind, CompletionList, EditorKeymapPreset, IndentEngine,
    RichHtmlCodec, SearchReplaceState, SymbolIndex, SyntaxRegistry,
};

#[test]
fn completion_indent_brackets_search_symbols_html_and_multilang_work() {
    // 1. 补全列表：过滤 + 键盘循环选择 + 确认插入文本。
    let mut comp = CompletionList::new(vec![
        CompletionItem::new("println!", CompletionKind::Macro, "println!(\"$0\")"),
        CompletionItem::new("parse", CompletionKind::Method, "parse()"),
        CompletionItem::new("push", CompletionKind::Method, "push()"),
    ]);
    comp.filter("p");
    assert_eq!(comp.visible_items().len(), 3);
    comp.select_next();
    assert_eq!(
        comp.selected_item().map(CompletionItem::label),
        Some("parse")
    );

    // 2. 自动缩进 + 括号匹配 + 自动闭合。
    let indent = IndentEngine::spaces(4);
    assert_eq!(indent.auto_indent_after_newline("    if ok {"), "        ");
    assert_eq!(indent.auto_close_pair('('), Some(')'));
    assert_eq!(
        indent.find_matching_bracket("fn f(a: (i32)) {}", 4),
        Some(13)
    );

    // 3. 搜索替换 UI 模型与符号跳转索引。
    let mut sr = SearchReplaceState::new("foo", "bar");
    sr.refresh("foo one foo two");
    assert_eq!(sr.match_count(), 2);
    sr.next_match();
    assert_eq!(sr.active_index(), 1);
    assert_eq!(sr.replace_all("foo one foo two"), "bar one bar two");

    let sym = SymbolIndex::scan("pub fn alpha() {}\nstruct Beta {}\nenum Gamma {}");
    assert_eq!(sym.search("Bet").len(), 1);
    assert_eq!(sym.search("Bet")[0].line(), 1);

    // 4. 富文档 HTML 剪贴板往返（纯文本实体转义 + 外部 HTML 标签剥离）+ 多键位预设 + 15+ 扩展内置语言。
    let html = RichHtmlCodec::paragraphs_to_html(&["Hello Apex & Co", "Line 2"]);
    let back = RichHtmlCodec::html_to_paragraphs(&html);
    assert_eq!(back, vec!["Hello Apex & Co", "Line 2"]);
    assert_eq!(
        RichHtmlCodec::html_to_paragraphs("<p>Hello <b>Apex</b></p>\n<p>Line 2</p>"),
        vec!["Hello Apex", "Line 2"]
    );
    assert_eq!(EditorKeymapPreset::ALL.len(), 3);

    let reg = SyntaxRegistry::with_extended_builtins();
    assert!(reg.language_count() >= 15);
}
