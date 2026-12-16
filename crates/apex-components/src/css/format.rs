//! 纯 Rust 确定性 CSS 格式化器与压缩器（对齐 `docs/COVERAGE-LEDGERS.md` §10 `JALIUM-26` Prettier 等价能力）。
//!
//! 特点：零外部依赖、支持嵌套规则（`@media` / `@layer` / `@supports`）、属性标准化缩进、
//! 字符串字面量保护与单行压缩模式。

/// CSS 格式化选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CssFormatOptions {
    indent_spaces: usize,
    minify: bool,
}

impl CssFormatOptions {
    /// 构造 CSS 格式化选项。
    #[must_use]
    pub const fn new(indent_spaces: usize, minify: bool) -> Self {
        Self {
            indent_spaces,
            minify,
        }
    }

    /// 构造单行压缩模式选项。
    #[must_use]
    pub const fn minified() -> Self {
        Self {
            indent_spaces: 0,
            minify: true,
        }
    }

    /// 每级缩进空格数。
    #[must_use]
    pub const fn indent_spaces(&self) -> usize {
        self.indent_spaces
    }

    /// 是否压缩为单行输出。
    #[must_use]
    pub const fn minify(&self) -> bool {
        self.minify
    }
}

impl Default for CssFormatOptions {
    fn default() -> Self {
        Self {
            indent_spaces: 2,
            minify: false,
        }
    }
}

/// 按默认两空格缩进格式化一段 CSS 文本。
#[must_use]
pub fn format_css(input: &str) -> String {
    format_css_with_options(input, CssFormatOptions::default())
}

/// 按指定选项格式化或压缩一段 CSS 文本。
#[must_use]
pub fn format_css_with_options(input: &str, options: CssFormatOptions) -> String {
    let stripped = strip_comments(input);
    let mut out = String::with_capacity(stripped.len() + 64);
    let mut depth = 0usize;
    let mut token = String::new();
    let mut in_quote: Option<char> = None;
    let mut escaped = false;

    let push_indent = |buf: &mut String, level: usize, opts: CssFormatOptions| {
        if !opts.minify {
            for _ in 0..(level * opts.indent_spaces) {
                buf.push(' ');
            }
        }
    };

    for ch in stripped.chars() {
        if escaped {
            token.push(ch);
            escaped = false;
            continue;
        }
        if let Some(q) = in_quote {
            token.push(ch);
            if ch == '\\' {
                escaped = true;
            } else if ch == q {
                in_quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                in_quote = Some(ch);
                token.push(ch);
            }
            '{' => {
                let header = normalize_spaces(&token);
                token.clear();
                push_indent(&mut out, depth, options);
                out.push_str(&header);
                if options.minify {
                    out.push('{');
                } else {
                    out.push_str(" {\n");
                }
                depth += 1;
            }
            ';' => {
                let decl = format_declaration(&token, options.minify);
                token.clear();
                if !decl.is_empty() {
                    push_indent(&mut out, depth, options);
                    out.push_str(&decl);
                    out.push(';');
                    if !options.minify {
                        out.push('\n');
                    }
                }
            }
            '}' => {
                let trailing = format_declaration(&token, options.minify);
                token.clear();
                if !trailing.is_empty() {
                    push_indent(&mut out, depth, options);
                    out.push_str(&trailing);
                    out.push(';');
                    if !options.minify {
                        out.push('\n');
                    }
                }
                depth = depth.saturating_sub(1);
                push_indent(&mut out, depth, options);
                out.push('}');
                if !options.minify {
                    out.push('\n');
                }
            }
            _ => token.push(ch),
        }
    }
    let tail = normalize_spaces(&token);
    if !tail.is_empty() {
        out.push_str(&tail);
        if !options.minify {
            out.push('\n');
        }
    }
    out
}

fn strip_comments(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut in_quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            out.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                i += 1;
                out.push(bytes[i] as char);
            } else if b == q {
                in_quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            in_quote = Some(b);
            out.push(b as char);
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        // 处理 UTF-8 多字节字符
        let rest = &input[i..];
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn normalize_spaces(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = false;
    let mut in_quote: Option<char> = None;
    for ch in raw.trim().chars() {
        if let Some(q) = in_quote {
            out.push(ch);
            if ch == q {
                in_quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_quote = Some(ch);
            prev_ws = false;
            out.push(ch);
        } else if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            prev_ws = false;
            out.push(ch);
        }
    }
    out
}

fn format_declaration(raw: &str, minify: bool) -> String {
    let cleaned = normalize_spaces(raw);
    if cleaned.is_empty() {
        return String::new();
    }
    if cleaned.starts_with('@') {
        return cleaned;
    }
    if let Some((prop, val)) = cleaned.split_once(':') {
        if minify {
            format!("{}:{}", prop.trim(), val.trim())
        } else {
            format!("{}: {}", prop.trim(), val.trim())
        }
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_nested_css_deterministically_and_supports_minify() {
        let raw = "/* banner */ .card{padding:12px;  color:#222} @media (min-width:640px){.card{gap:8px}}";
        let formatted = format_css(raw);
        assert!(formatted.contains(".card {\n  padding: 12px;\n  color: #222;\n}\n"));
        assert!(
            formatted.contains("@media (min-width:640px) {\n  .card {\n    gap: 8px;\n  }\n}\n")
        );

        let minified = format_css_with_options(
            raw,
            CssFormatOptions {
                indent_spaces: 2,
                minify: true,
            },
        );
        assert_eq!(
            minified,
            ".card{padding:12px;color:#222;}@media (min-width:640px){.card{gap:8px;}}"
        );
    }
}
