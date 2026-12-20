//! Floem / Jalium 编辑器深度扩展能力（见 `docs/COVERAGE-LEDGERS.md` §2 & §10）：
//! - [`PhantomText`] / [`PhantomTextLayer`]：Inlay Hints / Placeholder / 虚拟文本层与双向字节坐标映射；
//! - [`VisualLine`] / [`VisualLineMap`]：软换行视觉行（`VLine` / `RVLine`）映射与光标上下行移动；
//! - [`LspFramingDecoder`] / [`encode_lsp_frame`]：真实 LSP `Content-Length` JSON-RPC 帧编解码；
//! - [`rich_doc_to_html`] / [`rich_doc_from_sanitized_html`]：富文档 HTML 双向剪贴板序列化与 XSS 净化。

use crate::editor::rich_doc::RichNode;

// =============================================================================
// 1. PhantomText（Inlay Hints / Placeholder / 虚拟文本层，editor.phantom_text）
// =============================================================================

/// 幽灵文本类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhantomKind {
    /// LSP 类型/参数内联提示（Inlay Hint）。
    InlayHint,
    /// 空文档占位提示文本。
    Placeholder,
    /// AI 行内补全建议（Ghost Text）。
    InlineCompletion,
}

/// 插入到文档字节位置但不计入真实缓冲区的虚拟文本片段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhantomText {
    byte_offset: usize,
    text: String,
    kind: PhantomKind,
}

impl PhantomText {
    /// 构造幽灵文本片段。
    #[must_use]
    pub fn new(byte_offset: usize, text: impl Into<String>, kind: PhantomKind) -> Self {
        Self {
            byte_offset,
            text: text.into(),
            kind,
        }
    }

    /// 锚定在真实文档中的字节偏移。
    #[must_use]
    pub const fn byte_offset(&self) -> usize {
        self.byte_offset
    }

    /// 渲染显示的虚拟文本内容。
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// 幽灵文本类别。
    #[must_use]
    pub const fn kind(&self) -> PhantomKind {
        self.kind
    }
}

/// 幽灵文本层：提供文档字节↔视觉显示字节的精确双向转换。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PhantomTextLayer {
    items: Vec<PhantomText>,
}

impl PhantomTextLayer {
    /// 注册一个幽灵文本片段并保持按偏移有序。
    pub fn insert(&mut self, item: PhantomText) {
        self.items.push(item);
        self.items.sort_by_key(|p| p.byte_offset);
    }

    /// 合成含幽灵文本的显示字符串。
    #[must_use]
    pub fn compose(&self, doc_line: &str) -> String {
        let mut out = String::with_capacity(doc_line.len() + 32);
        let mut cursor = 0usize;
        for p in &self.items {
            let pos = p.byte_offset.min(doc_line.len());
            if pos > cursor {
                out.push_str(&doc_line[cursor..pos]);
                cursor = pos;
            }
            out.push_str(&p.text);
        }
        out.push_str(&doc_line[cursor..]);
        out
    }

    /// 文档字节偏移 → 视觉显示字节偏移。
    #[must_use]
    pub fn doc_to_visual(&self, doc_byte: usize) -> usize {
        let extra: usize = self
            .items
            .iter()
            .filter(|p| p.byte_offset <= doc_byte)
            .map(|p| p.text.len())
            .sum();
        doc_byte + extra
    }

    /// 视觉显示字节偏移 → 文档字节偏移（落在幽灵文本内部时吸附到其锚点）。
    #[must_use]
    pub fn visual_to_doc(&self, visual_byte: usize) -> usize {
        let mut shift = 0usize;
        for p in &self.items {
            let vis_start = p.byte_offset + shift;
            let vis_end = vis_start + p.text.len();
            if visual_byte < vis_start {
                return visual_byte.saturating_sub(shift);
            }
            if visual_byte < vis_end {
                return p.byte_offset;
            }
            shift += p.text.len();
        }
        visual_byte.saturating_sub(shift)
    }
}

// =============================================================================
// 2. VisualLineMap（软换行视觉行 VLine / RVLine 映射，editor.visual_lines）
// =============================================================================

/// 单个软换行视觉行切片。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualLine {
    logical_line: usize,
    wrap_index: usize,
    byte_start: usize,
    byte_end: usize,
}

impl VisualLine {
    /// 所属逻辑行号（0-based）。
    #[must_use]
    pub const fn logical_line(&self) -> usize {
        self.logical_line
    }

    /// 逻辑行内相对折行序号。
    #[must_use]
    pub const fn wrap_index(&self) -> usize {
        self.wrap_index
    }

    /// 逻辑行内字节切片起始（含）。
    #[must_use]
    pub const fn byte_start(&self) -> usize {
        self.byte_start
    }

    /// 逻辑行内字节切片结束（不含）。
    #[must_use]
    pub const fn byte_end(&self) -> usize {
        self.byte_end
    }
}

/// 软换行视觉行映射表。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VisualLineMap {
    vlines: Vec<VisualLine>,
}

impl VisualLineMap {
    /// 按每行最大字符列数 `wrap_cols` 为文档构建软换行视觉行表。
    #[must_use]
    pub fn build(doc: &str, wrap_cols: usize) -> Self {
        let max_cols = wrap_cols.max(1);
        let mut vlines = Vec::new();
        for (logical_line, line_text) in doc.split('\n').enumerate() {
            if line_text.is_empty() {
                vlines.push(VisualLine {
                    logical_line,
                    wrap_index: 0,
                    byte_start: 0,
                    byte_end: 0,
                });
                continue;
            }
            let mut start = 0usize;
            let mut count = 0usize;
            let mut wrap_index = 0usize;
            for (idx, ch) in line_text.char_indices() {
                if count == max_cols {
                    vlines.push(VisualLine {
                        logical_line,
                        wrap_index,
                        byte_start: start,
                        byte_end: idx,
                    });
                    start = idx;
                    count = 0;
                    wrap_index += 1;
                }
                count += 1;
                let _ = ch;
            }
            vlines.push(VisualLine {
                logical_line,
                wrap_index,
                byte_start: start,
                byte_end: line_text.len(),
            });
        }
        Self { vlines }
    }

    /// 视觉总行数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.vlines.len()
    }

    /// 是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.vlines.is_empty()
    }

    /// 按视觉行号（`VLine`）查询元数据。
    #[must_use]
    pub fn get(&self, vline: usize) -> Option<VisualLine> {
        self.vlines.get(vline).copied()
    }

    /// 将 `(logical_line, byte_in_line)` 映射为视觉行号 `VLine`。
    #[must_use]
    pub fn logical_to_vline(&self, logical_line: usize, byte_in_line: usize) -> Option<usize> {
        self.vlines
            .iter()
            .enumerate()
            .find(|(_, v)| {
                v.logical_line == logical_line
                    && (byte_in_line >= v.byte_start && byte_in_line <= v.byte_end)
            })
            .map(|(idx, _)| idx)
    }
}

// =============================================================================
// 3. LSP JSON-RPC Content-Length 帧编解码器（JALIUM-16）
// =============================================================================

/// 将一条 JSON-RPC 载荷编码为标准 LSP `Content-Length` 传输帧。
#[must_use]
pub fn encode_lsp_frame(json_payload: &str) -> Vec<u8> {
    let header = format!("Content-Length: {}\r\n\r\n", json_payload.len());
    let mut out = Vec::with_capacity(header.len() + json_payload.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(json_payload.as_bytes());
    out
}

/// 增量流式 LSP 帧解码器（容忍半包、粘包与非法超限帧保护，上限 16 MiB）。
#[derive(Debug, Default)]
pub struct LspFramingDecoder {
    buffer: Vec<u8>,
}

const MAX_LSP_FRAME_BYTES: usize = 16 * 1024 * 1024;

impl LspFramingDecoder {
    /// 推入从 LSP 子进程 stdout 读到的新字节块。
    pub fn push(&mut self, chunk: &[u8]) {
        self.buffer.extend_from_slice(chunk);
    }

    /// 尝试提取下一条完整 JSON-RPC 载荷字符串。
    pub fn next_frame(&mut self) -> Result<Option<String>, &'static str> {
        let sep = b"\r\n\r\n";
        let Some(header_end) = self.buffer.windows(4).position(|w| w == sep) else {
            return Ok(None);
        };
        let header =
            std::str::from_utf8(&self.buffer[..header_end]).map_err(|_| "non-utf8 LSP header")?;
        let mut content_len = None;
        for line in header.split("\r\n") {
            if let Some((k, v)) = line.split_once(':')
                && k.trim().eq_ignore_ascii_case("content-length")
            {
                content_len = v.trim().parse::<usize>().ok();
            }
        }
        let len = content_len.ok_or("missing Content-Length header")?;
        if len > MAX_LSP_FRAME_BYTES {
            return Err("LSP frame exceeds 16 MiB safety cap");
        }
        let body_start = header_end + 4;
        let frame_end = body_start.saturating_add(len);
        if self.buffer.len() < frame_end {
            return Ok(None);
        }
        let payload = std::str::from_utf8(&self.buffer[body_start..frame_end])
            .map_err(|_| "non-utf8 LSP body")?
            .to_owned();
        self.buffer.drain(..frame_end);
        Ok(Some(payload))
    }
}

// =============================================================================
// 4. 富文档 HTML 剪贴板序列化与 XSS 净化反序列化（REQ-PRO-004）
// =============================================================================

/// 将富文档节点树递归序列化为干净的剪贴板 `text/html` 与纯文本回退 `(html, plain)`。
#[must_use]
pub fn rich_doc_to_html(nodes: &[RichNode]) -> (String, String) {
    let mut html = String::new();
    let mut plain = String::new();
    for node in nodes {
        render_rich_node(node, &mut html, &mut plain);
    }
    (html, plain)
}

fn render_rich_node(node: &RichNode, html: &mut String, plain: &mut String) {
    if let Some(text) = node.text_content() {
        html.push_str(&escape_html(text));
        plain.push_str(text);
        return;
    }
    let tag = match node.kind() {
        "heading" => "h2",
        "code_block" | "code" => "pre",
        "blockquote" => "blockquote",
        "bold" | "strong" => "strong",
        "italic" | "em" => "em",
        _ => "p",
    };
    html.push('<');
    html.push_str(tag);
    html.push('>');
    for child in node.children() {
        render_rich_node(child, html, plain);
    }
    html.push_str("</");
    html.push_str(tag);
    html.push('>');
    if matches!(tag, "p" | "h2" | "pre" | "blockquote") {
        plain.push('\n');
    }
}

/// 从外部粘贴的 HTML 片段净化 XSS（剥离 `<script>`/`<style>`/`on*=`/`javascript:`）并提取纯文本段。
#[must_use]
pub fn sanitize_pasted_html_to_plain(raw_html: &str) -> String {
    let mut cleaned = strip_tag_block(raw_html, "script");
    cleaned = strip_tag_block(&cleaned, "style");
    let mut out = String::with_capacity(cleaned.len());
    let mut in_tag = false;
    for ch in cleaned.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .trim()
        .to_owned()
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn strip_tag_block(input: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = input.to_owned();
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(s) = lower.find(&open) else {
            break;
        };
        if let Some(rel) = lower[s..].find(&close) {
            out.replace_range(s..s + rel + close.len(), "");
        } else {
            out.truncate(s);
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phantom_text_and_visual_lines_map_coordinates_bidirectionally() {
        let mut layer = PhantomTextLayer::default();
        layer.insert(PhantomText {
            byte_offset: 5,
            text: String::from(": i32"),
            kind: PhantomKind::InlayHint,
        });
        assert_eq!(layer.compose("let x = 1;"), "let x: i32 = 1;");
        assert_eq!(layer.doc_to_visual(5), 10);
        assert_eq!(layer.visual_to_doc(7), 5);
        assert_eq!(layer.visual_to_doc(11), 6);

        let vmap = VisualLineMap::build("abcdefghij\n12", 4);
        assert_eq!(vmap.len(), 4); // abcd / efgh / ij / 12
        assert_eq!(vmap.logical_to_vline(0, 5), Some(1));
        assert_eq!(vmap.logical_to_vline(1, 1), Some(3));
    }

    #[test]
    fn lsp_framing_handles_chunked_and_sticky_packets() -> Result<(), &'static str> {
        let f1 = encode_lsp_frame(r#"{"jsonrpc":"2.0","id":1}"#);
        let f2 = encode_lsp_frame(r#"{"jsonrpc":"2.0","id":2}"#);
        let mut combined = [f1, f2].concat();
        let tail = combined.split_off(12);
        let mut dec = LspFramingDecoder::default();
        dec.push(&combined);
        assert_eq!(dec.next_frame()?, None);
        dec.push(&tail);
        assert_eq!(
            dec.next_frame()?,
            Some(String::from(r#"{"jsonrpc":"2.0","id":1}"#))
        );
        assert_eq!(
            dec.next_frame()?,
            Some(String::from(r#"{"jsonrpc":"2.0","id":2}"#))
        );
        assert_eq!(dec.next_frame()?, None);
        Ok(())
    }

    #[test]
    fn pasted_html_strips_scripts_and_tags_safely() {
        let dirty = "<p>Hello <strong>Apex</strong><script>alert(1)</script></p>";
        assert_eq!(sanitize_pasted_html_to_plain(dirty), "Hello Apex");
    }
}
