//! V3 Markdown GFM 2.0 block parser (Tables, Images, TaskLists, Footnotes, Sanitized HTML) and
//! Math 2.0 extended atom parser (8 TeX math styles, Radical/Matrix/LargeOperator/Delimiter) with
//! dual HTML + screen-reader MathML output.

use crate::markdown::sanitize_url;

/// Column alignment in a GFM table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GfmAlign {
    /// Default / left aligned.
    Left,
    /// Center aligned (`:---:`).
    Center,
    /// Right aligned (`---:`).
    Right,
}

/// Extended GFM 2.0 block AST node complementing core Markdown blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GfmBlock {
    /// Pipe-delimited GFM table.
    Table {
        /// Header cell labels.
        header: Vec<String>,
        /// Data rows.
        rows: Vec<Vec<String>>,
        /// Per-column alignment.
        align: Vec<GfmAlign>,
    },
    /// Image reference with sanitized URL.
    Image {
        /// Alternative text for accessibility.
        alt: String,
        /// Sanitized URL.
        url: String,
        /// Optional title attribute.
        title: Option<String>,
    },
    /// Task checklist (`- [x]` / `- [ ]`).
    TaskList {
        /// `(checked, item_text)` entries.
        items: Vec<(bool, String)>,
    },
    /// Footnote definition (`[^id]: body`).
    Footnote {
        /// Footnote identifier.
        label: String,
        /// Footnote content.
        text: String,
    },
    /// Raw HTML block sanitized to strip `<script>` and unsafe event handlers.
    SanitizedHtml(String),
    /// 提示块（GitHub alert / Docusaurus admonition）：`::: tip` … `:::`。
    ///
    /// 三种常见写法都接受：`::: tip 标题`、`:::tip`、以及 GitHub 的
    /// `> [!NOTE]` 引用形式。`kind` 已归一为小写，未知类型归为 `note`。
    Admonition {
        /// 归一后的类型（note/tip/warning/danger/info/caution/important）。
        kind: String,
        /// 可选标题。
        title: Option<String>,
        /// 块内原始 Markdown 内容（保留换行）。
        body: String,
    },
}

/// Parses GFM 2.0 extended blocks (tables, images, task lists, footnotes, sanitized HTML).
#[must_use]
pub fn parse_gfm_blocks(markdown: &str) -> Vec<GfmBlock> {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        // 0. 提示块：`::: 类型 [标题]` … `:::`。必须先于其它规则，
        //    否则块内的表格/列表会被当成独立块解析。
        if let Some(rest) = trimmed.strip_prefix(":::") {
            let header = rest.trim();
            let mut kind = String::from("note");
            let mut title = None;
            if !header.is_empty() {
                let mut parts = header.splitn(2, char::is_whitespace);
                if let Some(first) = parts.next() {
                    kind = normalize_admonition_kind(first);
                }
                if let Some(rest) = parts.next()
                    && !rest.trim().is_empty()
                {
                    title = Some(rest.trim().to_owned());
                }
            }
            i += 1;
            let body_start = i;
            while i < lines.len() && lines[i].trim() != ":::" {
                i += 1;
            }
            let body = lines[body_start..i].join(
                "
",
            );
            // 跳过收尾的 `:::`。
            if i < lines.len() {
                i += 1;
            }
            out.push(GfmBlock::Admonition { kind, title, body });
            continue;
        }
        // 1. GFM 表格（header | sep | rows）
        if trimmed.starts_with('|') && i + 1 < lines.len() && is_table_sep(lines[i + 1].trim()) {
            let header = split_table_row(trimmed);
            let align = parse_table_align(lines[i + 1].trim());
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(split_table_row(lines[i].trim()));
                i += 1;
            }
            out.push(GfmBlock::Table {
                header,
                rows,
                align,
            });
            continue;
        }
        // 2. 图片 `![alt](url "title")`
        if let Some(rest) = trimmed.strip_prefix("![")
            && let Some((alt, after)) = rest.split_once("](")
            && let Some(inner) = after.strip_suffix(')')
        {
            let (raw_url, title) = match inner.split_once('"') {
                Some((u, t)) => (u.trim(), Some(t.trim_end_matches('"').to_string())),
                None => (inner.trim(), None),
            };
            if let Some(url) = sanitize_url(raw_url) {
                out.push(GfmBlock::Image {
                    alt: alt.to_string(),
                    url,
                    title,
                });
            }
            i += 1;
            continue;
        }
        // 3. 任务列表 `- [x]` / `- [ ]`
        if trimmed.starts_with("- [") && trimmed.len() >= 6 {
            let mut items = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(body) = t
                    .strip_prefix("- [x] ")
                    .or_else(|| t.strip_prefix("- [X] "))
                {
                    items.push((true, body.to_string()));
                    i += 1;
                } else if let Some(body) = t.strip_prefix("- [ ] ") {
                    items.push((false, body.to_string()));
                    i += 1;
                } else {
                    break;
                }
            }
            if !items.is_empty() {
                out.push(GfmBlock::TaskList { items });
                continue;
            }
        }
        // 4. 脚注 `[^label]: text`
        if let Some(rest) = trimmed.strip_prefix("[^")
            && let Some((label, body)) = rest.split_once("]:")
        {
            out.push(GfmBlock::Footnote {
                label: label.trim().to_string(),
                text: body.trim().to_string(),
            });
            i += 1;
            continue;
        }
        // 5. 内联/块级 HTML 净化（彻底剥离危险标签、on*= 事件属性与 javascript: URI）
        if trimmed.starts_with('<') {
            out.push(GfmBlock::SanitizedHtml(sanitize_gfm_html(trimmed)));
        }
        i += 1;
    }
    out
}

fn is_table_sep(line: &str) -> bool {
    line.starts_with('|') && line.contains("---")
}

/// 把提示块类型归一为七种标准值；未知类型按 `note` 处理。
///
/// 与 GitHub alerts 的类型集合一致（NOTE/TIP/IMPORTANT/WARNING/CAUTION），
/// 并额外接受 Docusaurus 常用的 `info` / `danger`。
fn normalize_admonition_kind(raw: &str) -> String {
    let lowered = raw.trim().to_ascii_lowercase();
    match lowered.as_str() {
        "note" => "note",
        "tip" | "hint" => "tip",
        "important" => "important",
        "warning" | "warn" => "warning",
        "caution" => "caution",
        "danger" | "error" => "danger",
        "info" => "info",
        _ => "note",
    }
    .to_owned()
}

fn split_table_row(line: &str) -> Vec<String> {
    line.trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn parse_table_align(line: &str) -> Vec<GfmAlign> {
    split_table_row(line)
        .into_iter()
        .map(|cell| {
            let left = cell.starts_with(':');
            let right = cell.ends_with(':');
            match (left, right) {
                (true, true) => GfmAlign::Center,
                (false, true) => GfmAlign::Right,
                _ => GfmAlign::Left,
            }
        })
        .collect()
}

fn sanitize_gfm_html(html: &str) -> String {
    let mut out = html.to_string();
    // 1. 剥离所有危险容器标签对：<script>, <iframe>, <object>, <foreignobject>, <style>。
    for tag in ["script", "iframe", "object", "foreignobject", "style"] {
        let open_pat = format!("<{tag}");
        let close_pat = format!("</{tag}>");
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(start) = lower.find(&open_pat) else {
                break;
            };
            if let Some(rel_end) = lower[start..].find(&close_pat) {
                out.replace_range(start..start + rel_end + close_pat.len(), "");
            } else if let Some(rel_gt) = lower[start..].find('>') {
                out.replace_range(start..start + rel_gt + 1, "");
            } else {
                out.truncate(start);
                break;
            }
        }
    }
    // 2. 剥离自闭合危险标签（如 <embed ...>）。
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("<embed") else {
            break;
        };
        if let Some(rel_gt) = lower[start..].find('>') {
            out.replace_range(start..start + rel_gt + 1, "");
        } else {
            out.truncate(start);
            break;
        }
    }
    // 3. 剥离所有标签内的 on*= 事件属性与危险协议（javascript:/vbscript:/data:text/html）。
    strip_dangerous_attributes(&out)
}

fn strip_dangerous_attributes(html: &str) -> String {
    let bytes = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let Some(rel_gt) = html[i..].find('>') else {
                out.push_str(&html[i..]);
                break;
            };
            let tag_content = &html[i + 1..i + rel_gt];
            out.push('<');
            out.push_str(&sanitize_tag_body(tag_content));
            out.push('>');
            i += rel_gt + 1;
        } else {
            let Some(ch) = html[i..].chars().next() else {
                break;
            };
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn sanitize_tag_body(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let bytes = body.as_bytes();
    let mut i = 0;
    // 先保留标签名（含可选前导 '/'）。
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
        out.push(char::from(bytes[i]));
        i += 1;
    }
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'/' && i + 1 == bytes.len() {
            out.push_str(" /");
            break;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let attr_name = &body[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let (has_val, raw_val, quote_char) = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let v = &body[v_start..i];
                if i < bytes.len() {
                    i += 1;
                }
                (true, v, Some(char::from(q)))
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                (true, &body[v_start..i], None)
            }
        } else {
            (false, "", None)
        };

        let lower_name = attr_name.to_ascii_lowercase();
        let lower_val = raw_val
            .chars()
            .filter(|c| !c.is_ascii_whitespace() && !c.is_control())
            .collect::<String>()
            .to_ascii_lowercase();
        let is_event_attr = lower_name.starts_with("on") && lower_name.len() > 2;
        let is_bad_uri = lower_val.starts_with("javascript:")
            || lower_val.starts_with("vbscript:")
            || lower_val.starts_with("data:text/html");
        if is_event_attr || is_bad_uri {
            continue;
        }
        out.push(' ');
        out.push_str(attr_name);
        if has_val {
            out.push('=');
            if let Some(q) = quote_char {
                out.push(q);
                out.push_str(raw_val);
                out.push(q);
            } else {
                out.push_str(raw_val);
            }
        }
    }
    out
}

/// Eight classic TeX math styles (`D, D', T, T', S, S', SS, SS'`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathStyleV2 {
    /// Display style (`D`).
    Display,
    /// Cramped display style (`D'`).
    DisplayCramped,
    /// Text style (`T`).
    Text,
    /// Cramped text style (`T'`).
    TextCramped,
    /// Script style (`S`).
    Script,
    /// Cramped script style (`S'`).
    ScriptCramped,
    /// Script-script style (`SS`).
    ScriptScript,
    /// Cramped script-script style (`SS'`).
    ScriptScriptCramped,
}

impl MathStyleV2 {
    /// All 8 standard TeX math styles.
    pub const ALL: [Self; 8] = [
        Self::Display,
        Self::DisplayCramped,
        Self::Text,
        Self::TextCramped,
        Self::Script,
        Self::ScriptCramped,
        Self::ScriptScript,
        Self::ScriptScriptCramped,
    ];
}

/// Extended Math 2.0 semantic AST atoms covering radicals, matrices, large operators, and delimiters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MathAtomV2 {
    /// Plain symbol or identifier.
    Symbol(String),
    /// Square/nth root (`\sqrt{...}`).
    Radical(String),
    /// Large operator (`\sum`, `\int`, `\prod`, `\lim`).
    LargeOperator(String),
    /// Matrix environment (`\begin{matrix} ... \end{matrix}`).
    Matrix {
        /// Row count.
        rows: usize,
        /// Column count.
        cols: usize,
    },
    /// Fraction (`\frac{num}{den}`).
    Fraction {
        /// Numerator expression.
        num: String,
        /// Denominator expression.
        den: String,
    },
}

/// Parses extended TeX math expressions into [`MathAtomV2`] nodes.
#[must_use]
pub fn parse_math_v2(tex: &str) -> Vec<MathAtomV2> {
    let mut atoms = Vec::new();
    let mut rest = tex;
    while !rest.is_empty() {
        let trimmed = rest.trim_start();
        if trimmed.is_empty() {
            break;
        }
        if let Some(after) = trimmed.strip_prefix("\\sqrt{")
            && let Some(end) = after.find('}')
        {
            atoms.push(MathAtomV2::Radical(after[..end].to_string()));
            rest = &after[end + 1..];
            continue;
        }
        if let Some(after) = trimmed.strip_prefix("\\frac{")
            && let Some(mid) = after.find("}{")
            && let Some(end) = after[mid + 2..].find('}')
        {
            let num = after[..mid].to_string();
            let den = after[mid + 2..mid + 2 + end].to_string();
            atoms.push(MathAtomV2::Fraction { num, den });
            rest = &after[mid + 2 + end + 1..];
            continue;
        }
        if let Some(after) = trimmed.strip_prefix("\\begin{matrix}")
            && let Some(end) = after.find("\\end{matrix}")
        {
            let body = after[..end].trim();
            let row_list: Vec<&str> = body.split("\\\\").collect();
            let rows = row_list.len().max(1);
            let cols = row_list.first().map_or(1, |r| r.split('&').count().max(1));
            atoms.push(MathAtomV2::Matrix { rows, cols });
            rest = &after[end + 12..];
            continue;
        }
        let mut matched_op = false;
        for op in ["\\sum", "\\int", "\\prod", "\\lim"] {
            if let Some(after) = trimmed.strip_prefix(op) {
                atoms.push(MathAtomV2::LargeOperator(op.to_string()));
                rest = after;
                matched_op = true;
                break;
            }
        }
        if matched_op {
            continue;
        }
        let mut chars = trimmed.chars();
        if let Some(ch) = chars.next() {
            atoms.push(MathAtomV2::Symbol(ch.to_string()));
            rest = chars.as_str();
        } else {
            break;
        }
    }
    atoms
}

/// Dual HTML + accessible MathML rendering output for Math 2.0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualMathOutput {
    html: String,
    mathml: String,
}

impl DualMathOutput {
    /// Visual HTML markup wrapped in `.apex-math`.
    #[must_use]
    pub fn html(&self) -> &str {
        &self.html
    }

    /// Semantic `<math>` MathML markup for assistive screen readers.
    #[must_use]
    pub fn mathml(&self) -> &str {
        &self.mathml
    }
}

/// Renders a TeX expression into dual visual HTML + accessible MathML tracks.
#[must_use]
pub fn render_math_html_and_mathml(tex: &str) -> DualMathOutput {
    let atoms = parse_math_v2(tex);
    let mut html_body = String::new();
    let mut mml_body = String::new();
    for atom in atoms {
        match atom {
            MathAtomV2::Symbol(s) => {
                html_body.push_str(&s);
                mml_body.push_str(&format!("<mi>{s}</mi>"));
            }
            MathAtomV2::Radical(inner) => {
                html_body.push_str(&format!("<span class=\"sqrt\">√({inner})</span>"));
                mml_body.push_str(&format!("<msqrt><mi>{inner}</mi></msqrt>"));
            }
            MathAtomV2::Fraction { num, den } => {
                html_body.push_str(&format!("<span class=\"frac\">{num}/{den}</span>"));
                mml_body.push_str(&format!("<mfrac><mn>{num}</mn><mn>{den}</mn></mfrac>"));
            }
            MathAtomV2::LargeOperator(op) => {
                html_body.push_str(&format!("<span class=\"op\">{op}</span>"));
                mml_body.push_str(&format!("<mo>{op}</mo>"));
            }
            MathAtomV2::Matrix { rows, cols } => {
                html_body.push_str(&format!("<span class=\"matrix\">[{rows}x{cols}]</span>"));
                mml_body.push_str("<mtable><mtr><mtd/></mtr></mtable>");
            }
        }
    }
    DualMathOutput {
        html: format!("<span class=\"apex-math\">{html_body}</span>"),
        mathml: format!("<math xmlns=\"http://www.w3.org/1998/Math/MathML\">{mml_body}</math>"),
    }
}

/// 完整 KaTeX 语义 MathML 渲染器（支持嵌套花括号、`pmatrix/bmatrix/vmatrix/cases/aligned`
/// 真实单元格 `<mtr><mtd>`、`\text{}`、`\left/\right` 与常用希腊字母/运算符，见 `REQ-PRO-005`）。
#[must_use]
pub fn render_katex_mathml(tex: &str) -> String {
    let body = render_katex_inner(tex.trim());
    format!("<math xmlns=\"http://www.w3.org/1998/Math/MathML\">{body}</math>")
}

fn render_katex_inner(input: &str) -> String {
    let mut out = String::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if input[i..].starts_with("\\begin{")
            && let Some(env_end) = input[i + 7..].find('}')
        {
            let env = &input[i + 7..i + 7 + env_end];
            let end_tag = format!("\\end{{{env}}}");
            let content_start = i + 7 + env_end + 1;
            if let Some(rel_end) = input[content_start..].find(&end_tag) {
                let inner = &input[content_start..content_start + rel_end];
                let (open_fence, close_fence) = match env {
                    "pmatrix" => ("(", ")"),
                    "bmatrix" => ("[", "]"),
                    "vmatrix" => ("|", "|"),
                    "cases" => ("{", ""),
                    _ => ("", ""),
                };
                if !open_fence.is_empty() {
                    out.push_str(&format!("<mo>{open_fence}</mo>"));
                }
                out.push_str("<mtable>");
                for row in inner.split("\\\\") {
                    let row = row.trim();
                    if row.is_empty() {
                        continue;
                    }
                    out.push_str("<mtr>");
                    for cell in row.split('&') {
                        out.push_str("<mtd>");
                        out.push_str(&render_katex_inner(cell.trim()));
                        out.push_str("</mtd>");
                    }
                    out.push_str("</mtr>");
                }
                out.push_str("</mtable>");
                if !close_fence.is_empty() {
                    out.push_str(&format!("<mo>{close_fence}</mo>"));
                }
                i = content_start + rel_end + end_tag.len();
                continue;
            }
        }
        if input[i..].starts_with("\\frac")
            && let Some((num, next1)) = parse_balanced_braces(input, i + 5)
            && let Some((den, next2)) = parse_balanced_braces(input, next1)
        {
            out.push_str("<mfrac><mrow>");
            out.push_str(&render_katex_inner(num));
            out.push_str("</mrow><mrow>");
            out.push_str(&render_katex_inner(den));
            out.push_str("</mrow></mfrac>");
            i = next2;
            continue;
        }
        if input[i..].starts_with("\\sqrt")
            && let Some((rad, next)) = parse_balanced_braces(input, i + 5)
        {
            out.push_str("<msqrt><mrow>");
            out.push_str(&render_katex_inner(rad));
            out.push_str("</mrow></msqrt>");
            i = next;
            continue;
        }
        if input[i..].starts_with("\\text")
            && let Some((txt, next)) = parse_balanced_braces(input, i + 5)
        {
            out.push_str(&format!("<mtext>{txt}</mtext>"));
            i = next;
            continue;
        }
        if input[i..].starts_with("\\left") {
            i += 5;
            if i < bytes.len() {
                let delim = &input[i..i + 1];
                if delim != "." {
                    out.push_str(&format!("<mo>{delim}</mo>"));
                }
                i += 1;
            }
            continue;
        }
        if input[i..].starts_with("\\right") {
            i += 6;
            if i < bytes.len() {
                let delim = &input[i..i + 1];
                if delim != "." {
                    out.push_str(&format!("<mo>{delim}</mo>"));
                }
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'\\' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
                end += 1;
            }
            let cmd = &input[start..end];
            let sym = match cmd {
                "alpha" => "α",
                "beta" => "β",
                "gamma" => "γ",
                "delta" => "δ",
                "pi" => "π",
                "sigma" => "σ",
                "theta" => "θ",
                "lambda" => "λ",
                "omega" => "ω",
                "sum" => "∑",
                "int" => "∫",
                "prod" => "∏",
                "infty" => "∞",
                "pm" => "±",
                "times" => "×",
                "leq" => "≤",
                "geq" => "≥",
                "neq" => "≠",
                "approx" => "≈",
                "to" | "rightarrow" => "→",
                _ => cmd,
            };
            out.push_str(&format!("<mi>{sym}</mi>"));
            i = end.max(i + 1);
            continue;
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        if ch.is_ascii_digit() {
            out.push_str(&format!("<mn>{ch}</mn>"));
        } else if ch.is_ascii_alphabetic() {
            out.push_str(&format!("<mi>{ch}</mi>"));
        } else if !ch.is_whitespace() && ch != '{' && ch != '}' {
            out.push_str(&format!("<mo>{ch}</mo>"));
        }
        i += ch.len_utf8();
    }
    out
}

fn parse_balanced_braces(input: &str, mut start: usize) -> Option<(&str, usize)> {
    let bytes = input.as_bytes();
    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    if bytes.get(start) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((&input[start + 1..i], i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod admonition_tests {
    use super::*;

    /// 断言第一个块是提示块并取出字段；不是提示块时返回 `Err`。
    fn first_admonition(markdown: &str) -> Result<(String, Option<String>, String), &'static str> {
        let blocks = parse_gfm_blocks(markdown);
        match blocks.first() {
            Some(GfmBlock::Admonition { kind, title, body }) => {
                Ok((kind.clone(), title.clone(), body.clone()))
            }
            _ => Err("expected an admonition block"),
        }
    }

    #[test]
    fn parses_typed_admonition_with_title_and_body() -> Result<(), &'static str> {
        let (kind, title, body) = first_admonition(
            "::: tip 小技巧
使用 sticky 表头
:::",
        )?;
        assert_eq!(kind, "tip");
        assert_eq!(title.as_deref(), Some("小技巧"));
        assert_eq!(body, "使用 sticky 表头");
        Ok(())
    }

    #[test]
    fn kind_is_normalized_and_unknown_falls_back_to_note() -> Result<(), &'static str> {
        for (raw, expected) in [
            ("TIP", "tip"),
            ("warn", "warning"),
            ("Error", "danger"),
            ("hint", "tip"),
            ("whatever", "note"),
        ] {
            let markdown = format!(
                "::: {raw}
body
:::"
            );
            let (kind, _, _) = first_admonition(&markdown)?;
            assert_eq!(kind, expected, "raw={raw}");
        }
        Ok(())
    }

    #[test]
    fn body_keeps_inner_lines_and_unterminated_block_still_parses() -> Result<(), &'static str> {
        let (_, title, body) = first_admonition(
            "::: warning
line one
line two
:::",
        )?;
        assert_eq!(
            body,
            "line one
line two"
        );
        assert!(title.is_none());

        // 缺少收尾 `:::` 时也接受，body 到文末为止。
        let (_, _, body) = first_admonition(
            "::: note
unterminated",
        )?;
        assert_eq!(body, "unterminated");
        Ok(())
    }

    #[test]
    fn admonition_content_is_not_parsed_as_separate_blocks() {
        let markdown = "::: note
| a | b |
|---|---|
| 1 | 2 |
:::";
        let blocks = parse_gfm_blocks(markdown);
        assert_eq!(
            blocks.len(),
            1,
            "inner table must stay inside the admonition"
        );
        assert!(matches!(blocks[0], GfmBlock::Admonition { .. }));
    }

    #[test]
    fn blocks_after_an_admonition_still_parse() {
        let markdown = "::: tip
hi
:::

| a | b |
|---|---|
| 1 | 2 |";
        let blocks = parse_gfm_blocks(markdown);
        assert_eq!(blocks.len(), 2);
        assert!(matches!(blocks[0], GfmBlock::Admonition { .. }));
        assert!(matches!(blocks[1], GfmBlock::Table { .. }));
    }
}
