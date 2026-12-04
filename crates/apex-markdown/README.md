# apex-markdown

Apex 的流式 Markdown 解析器、KaTeX 风格数学公式盒模型、无 DOM 流程图布局引擎与安全消毒模块。

## 模块职责

- **流式解析（`StreamParser` & `parse_markdown`）**：支持标题、段落、围栏代码块、有序/无序列表、引用块、公式块、分割线及行内强调/代码/数学/链接，通过多粒度切分测试严格保证 **增量解析 == 全量解析**。
- **数学排版（`MathMetrics` / `layout_math`）**：支持 `\frac{a}{b}` 分数堆叠、上标/下标及基线对齐盒模型度量。
- **流程图布局（`parse_flowchart` / `layout_flowchart`）**：解析 Mermaid 风格流程图并基于字体度量进行分层 DAG 排布，不依赖浏览器 DOM `getBBox`。
- **安全消毒（`sanitize_url` / `sanitize_html_label` / `sanitize_svg`）**：阻断 `javascript:` / `vbscript:` / `data:text/html` URL，剥离 `<script>`、`<foreignObject>` 与内联 `on*=` 事件处理器。

## 快速使用

```rust
use apex_markdown::{StreamParser, MathMetrics, layout_math};

let mut stream = StreamParser::new();
stream.append("# Hello ");
stream.append("**Apex**\n");
assert_eq!(stream.blocks().len(), 1);

let boxed = layout_math("\\frac{a+b}{c}", MathMetrics::for_font_size(16.0));
assert!(boxed.total_height() > 16.0);
```

## 测试验证

```sh
cargo test -p apex-markdown --all-targets --all-features
cargo clippy -p apex-markdown --all-targets --all-features -- -D warnings
```
