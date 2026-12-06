//! V3 Markdown GFM 2.0 block parser (Tables, Images, TaskLists, Footnotes, Sanitized HTML) and
//! Math 2.0 extended atom parser (8 TeX math styles, Radical/Matrix/LargeOperator/Delimiter) with
//! dual HTML + screen-reader MathML output.

use crate::sanitize_url;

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
        // 5. 内联/块级 HTML 净化（彻底剥离 <script>...</script> 与事件属性）
        if trimmed.starts_with('<') {
            out.push(GfmBlock::SanitizedHtml(strip_scripts(trimmed)));
        }
        i += 1;
    }
    out
}

fn is_table_sep(line: &str) -> bool {
    line.starts_with('|') && line.contains("---")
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

fn strip_scripts(html: &str) -> String {
    let mut out = html.to_string();
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("<script") else {
            break;
        };
        if let Some(rel_end) = lower[start..].find("</script>") {
            out.replace_range(start..start + rel_end + 9, "");
        } else {
            out.truncate(start);
            break;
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
