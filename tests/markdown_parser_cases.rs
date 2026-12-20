//! All block and inline variants, unfinished tokens, and streaming update contracts.

extern crate apex as apex_base;
use apex_base::markdown::{
    Block, BlockUpdate, Inline, StreamParser, parse_inlines, parse_markdown,
};

#[test]
fn all_block_variants_and_incomplete_inline_tokens_parse() {
    let blocks = parse_markdown(
        "# Heading\r\n\r\nparagraph\nsecond\n\n> quote\n> next\n\n1. ordered\n2. next\n\n- bullet\n+ next\n\n---\n\n```rs\ncode\n```\n\n$$\nx\n$$",
    );
    assert_eq!(blocks.len(), 8);
    assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
    assert!(matches!(&blocks[1], Block::Paragraph(_)));
    assert!(matches!(&blocks[2], Block::BlockQuote(_)));
    assert!(matches!(&blocks[3], Block::List { ordered: true, .. }));
    assert!(matches!(&blocks[4], Block::List { ordered: false, .. }));
    assert_eq!(blocks[5], Block::ThematicBreak);
    assert!(matches!(&blocks[6], Block::CodeBlock { .. }));
    assert!(matches!(&blocks[7], Block::MathBlock(_)));
    for input in ["`", "$", "*", "**", "[label](unfinished", "[", "中"] {
        assert_eq!(parse_inlines(input), vec![Inline::Text(input.into())]);
    }
    assert!(parse_inlines("").is_empty());
    let inlines = parse_inlines("`code`$x$**strong***em*[link](javascript:bad)");
    assert_eq!(
        inlines,
        vec![
            Inline::Code("code".into()),
            Inline::MathInline("x".into()),
            Inline::Strong("strong".into()),
            Inline::Emphasis("em".into()),
            Inline::Link {
                label: "link".into(),
                url: "".into()
            }
        ]
    );
}

#[test]
fn streaming_emits_only_append_and_changed_block_updates() {
    let mut parser = StreamParser::new();
    assert!(parser.append("").is_empty());
    assert!(matches!(
        &parser.append("# Title")[0],
        BlockUpdate::Append { index: 0, .. }
    ));
    assert!(matches!(
        &parser.append(" extended")[0],
        BlockUpdate::Replace { index: 0, .. }
    ));
    assert!(parser.append("\n").is_empty());
    parser.append("\nparagraph");
    assert_eq!(parser.source(), "# Title extended\n\nparagraph");
    assert_eq!(parser.blocks(), parse_markdown(parser.source()));
}
