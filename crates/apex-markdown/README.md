# apex-markdown

Apex 的 Markdown 文档引擎：流式块级解析、行映射增量文档、GFM 扩展块、纯 Rust Mermaid 渲染、TeX 数学盒模型与严格 HTML/SVG/URL 消毒。

## 模块作用

- **定位**：纯数据层的解析、排版度量与安全边界组件。为 `apex-app` 的预览/编辑器与 `apex-canvas` 的 SVG 导入提供 AST、布局坐标和消毒函数；不触碰 GPU 与 DOM。
- **依赖**：无第三方运行时依赖；可选 `logging` feature 启用 `apex-log`，在 `StreamParser::append` 记录块增量数量。
- **边界**：只输出 `Block` / `Inline` / `GfmBlock` / `LayoutNode` / `MathBox` 等纯 Rust 值；Mermaid 渲染是子集实现（横排 + `<line>`），不是完整 dagre。

## 已实现功能

### 解析与增量（`parser.rs`、`ast.rs`、`incremental.rs`）

- `parse_markdown`：ATX 标题（1–6 级）、段落、围栏代码块（保留 info string）、有序/无序列表、块引用、`$$` 公式块、`---`/`***`/`___` 分割线。
- `parse_inlines`：`**strong**`、`*em*`、`` `code` ``、`$math$`、`[label](url)`；链接目标经 `sanitize_url`，非法 URL 置空。
- `StreamParser::{new, append, blocks, source}` 返回 `BlockUpdate::{Append, Replace}` 增量差分。
- `IncrementalDocument::{from_source, blocks, block_at_line, patch_lines, serialize_markdown, active_syntax_decorations}`；`SourceBlock` 暴露 `block_id`、`start_line`、`end_line`、`raw`、`block`。`patch_lines` 只重解析相交块并平移后续行号。

### 扩展与排版（`gfm_math_v3.rs`、`math.rs`、`diagram.rs`、`mermaid_math.rs`）

- `parse_gfm_blocks` 识别 `GfmBlock::{Table, Image, TaskList, Footnote, SanitizedHtml}`，`GfmAlign::{Left, Center, Right}` 由分隔行推导。
- `parse_math_v2` 识别 `MathAtomV2::{Symbol, Radical, LargeOperator, Matrix { rows, cols }, Fraction { num, den }}`；`render_math_html_and_mathml` 同时产出可视化 HTML 与无障碍 MathML（`DualMathOutput::{html, mathml}`）；`MathStyleV2::ALL` 列出 8 种数学样式。
- `MathMetrics::for_font_size` + `layout_math` 支持 `\frac`、`^`、`_`，产出带 `width`/`ascent`/`descent`/`total_height` 的 `MathBox`。
- `parse_flowchart` 解析 `A[Start] --> B[End]` 子集，标签经 `sanitize_html_label`；`layout_flowchart` 用 Kahn 拓扑排序分层并计算 `LayoutNode` 坐标。
- `sanitize_mermaid` 去行尾 `;`、`:::class`，把 `A --> B & C` 展开为两条边。
- `render_mermaid_to_svg` 输出带 `role="img"`、`<title>`、`<desc>` 的 `<svg>`，支持 CJK 标签与 `subgraph` 虚线框；`MAX_MERMAID_TEXT_SIZE = 50_000`、`MAX_MERMAID_EDGES = 500` 超限返回 `Err`。
- `DiagramRegistry::{with_defaults, register_layout, resolve_layout}` 内置 `layered`/`dagre`/`grid`，未知布局回退 `layered`。
- `MathEngine::{define_macro, define_symbol, define_function, set_trust_policy, is_trusted, expand_macros, to_speech, layout_cached, cache_hits}`：默认 `max_expand = 64`，循环宏返回 `MathError::MaxExpandExceeded`；`VList::{push_box, total_height, max_width}` 提供垂直堆叠原语。

### 安全边界与工作室能力（`sanitize.rs`、`studio.rs`）

- `sanitize_url` 拒绝 `javascript:`、`vbscript:`、`data:text/html`，放行 http(s)、mailto、`#fragment` 与相对路径；`sanitize_html_label` 移除 `<script>`/`<style>` 后剥离所有标签。
- `sanitize_svg` 额外移除 `<foreignObject>`、内联 `on*=` 与 `javascript:`；`validate_local_asset_path` 对两侧 canonicalize 后用 `starts_with` 判定，阻断 `../` 与符号链接逃逸。
- `apply_block_input_rule` 映射 `"heading:2"` / `"task_list"` / `"code_fence"` 等命令；`MarkdownViewMode::{Source, LivePreview, Split}`。
- `SyncScrollMap::{source_line_to_preview_y, preview_y_to_source_line}` 在 `SourceAnchor` 间线性插值，`ECHO_SUPPRESSION_MS = 100` 内抑制反向回声。
- `PreviewEditPatch::apply` 回写整行；`parse_wiki_links` / `resolve_wiki_embed` 解析 `[[target#section]]`、`![[...]]` 并检测环（`had_cycle`）。
- `parse_marp_slides` 读 `marp: true` frontmatter 并按顶层 `---` 切页；`export_single_file_html` 输出内嵌 CSS、标题锚点与 `language-<lang>` 代码块；`MarkdownBudget::DEFAULT` 为 8 MiB 输入 / 64 KiB 单块。

## 实现原理

流式解析的正确性来自“增量恒等于全量”：每次 `append` 对完整缓冲重新 `parse_markdown`，再与上次块列表做前缀对齐差异。

```mermaid
flowchart LR
    C1["chunk 1"] --> B["buffer += chunk"]
    C2["chunk 2"] --> B
    B --> P["parse_markdown(full_buffer)"]
    P --> D{"与上次块列表比较"}
    D -->|"同索引内容变化"| R["BlockUpdate::Replace"]
    D -->|"新增尾部块"| A["BlockUpdate::Append"]
```

```rust
// crates/apex-markdown/src/parser.rs
let parsed = parse_markdown(&self.buffer);
let common = self.blocks.len().min(parsed.len());
for (idx, block) in parsed.iter().enumerate().take(common) {
    if self.blocks[idx] != *block {
        updates.push(BlockUpdate::Replace { index: idx, block: block.clone() });
    }
}
```

`IncrementalDocument` 把粒度降到块：`patch_lines` 用 `position` / `rposition` 找出与 `start_line..end_line` 相交的首尾脏块，`splice` 替换后仅对后续块平移行号，`block_id` 保持不变，因此选区与装饰锚定不会失效。

Mermaid 渲染是无依赖的确定性流水线：先按 `MAX_MERMAID_TEXT_SIZE` 拒绝超长输入，再 `sanitize_mermaid` 预处理，逐行收集 `-->` 边与 `subgraph`，边数超过 `MAX_MERMAID_EDGES` 即返回 `Err`，最后节点按序横排、边画直线，并写入 `role="img"` / `<title>` / `<desc>`。

数学盒模型的关键是递归降维：`\frac` 用 0.8 倍字号排版分子分母，上标 0.7 倍并抬高 `ascent`，下标只加深 `descent`：

```rust
// crates/apex-markdown/src/math.rs
let sub_metrics = MathMetrics::for_font_size(metrics.font_size * 0.8);
let num = layout_math(num_str, sub_metrics);
let den = layout_math(den_str, sub_metrics);
let width = num.width.max(den.width) + metrics.font_size * 0.25;
let ascent = metrics.axis_height + metrics.rule_thickness * 2.0 + num.total_height();
```

## 使用方式

```rust
use apex_markdown::{
    Block, GfmBlock, MathEngine, MathMetrics, StreamParser, layout_math, parse_gfm_blocks,
    parse_markdown, render_mermaid_to_svg, sanitize_url,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. 流式解析：分块追加，增量返回块差分
    let mut stream = StreamParser::new();
    stream.append("# Hello ");
    stream.append("**Apex**\n\n```rust\nfn main() {}\n```\n");
    assert_eq!(stream.blocks().len(), 2);

    // 2. GFM 扩展（表格分隔行必须包含 `---`）
    let blocks = parse_gfm_blocks("| a | b |\n| :--- | ---: |\n| 1 | 2 |\n\n- [x] done");
    assert!(matches!(blocks[0], GfmBlock::Table { .. }));
    assert!(matches!(blocks[1], GfmBlock::TaskList { .. }));

    // 3. 数学排版 + 宏引擎缓存
    let boxed = layout_math("\\frac{a+b}{c}", MathMetrics::for_font_size(16.0));
    assert!(boxed.total_height() > 16.0);
    let mut engine = MathEngine::new();
    engine.define_symbol("\\alpha", "α");
    assert!(engine.layout_cached("\\frac{\\alpha}{2}", 18.0)?.width() > 0.0);

    // 4. Mermaid 子集渲染与 URL 消毒
    let svg = render_mermaid_to_svg("flowchart TD\nA[输入] --> B[输出]", true)?;
    assert!(svg.contains("role=\"img\""));
    assert!(sanitize_url("javascript:alert(1)").is_none());

    // 5. 全量解析入口
    let parsed = parse_markdown("# Title");
    assert!(matches!(parsed.first(), Some(Block::Heading { level: 1, .. })));
    Ok(())
}
```

## 测试与校验

```sh
cargo test -p apex-markdown --all-targets
cargo clippy -p apex-markdown --all-targets -- -D warnings
```

`tests/parser_cases.rs`、`tests/incremental_cases.rs`、`tests/sanitize_cases.rs`、`tests/math_cases.rs`、`tests/diagram_cases.rs`、`tests/v3_gfm_math2.rs`、`tests/domain6_markdown_mermaid_math.rs`、`tests/p0_security_regressions.rs` 分别覆盖解析、增量一致性、消毒、公式、图布局与安全回归。

## 已知边界

- `parse_markdown` 是行级解析器：不支持嵌套列表、引用内多块、引用式链接、Setext 标题与 HTML 块；缩进代码块未识别。
- `parse_inlines` 用非嵌套简单配对，不实现 CommonMark 分隔符栈；链接标签不再递归解析行内格式。
- `IncrementalDocument` 以空行/围栏/`$$` 粗切块，每块只保留首个 AST 节点。
- `StreamParser::append` 每次都全量重解析，差分只发生在输出层。
- `parse_math_v2` 只识别 `\sqrt`、`\frac`、`\begin{matrix}` 与 `\sum/\int/\prod/\lim`，`render_math_html_and_mathml` 的 HTML 为近似呈现。
- `layout_flowchart` 层内单行左到右排布，不做交叉最小化；`render_mermaid_to_svg` 不渲染边标签、节点形状与箭头。
- `MathEngine::to_speech` 是字符串替换式朗读，非语义化生成。
