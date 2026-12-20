//! Naive UI `css-render` 等价的运行时 CSS-in-JS 生成器。
//!
//! JS 侧的对象规则在这里以 Rust 结构声明，`css()` 生成样式文本，`parse()` 直接交给
//! 同一套 [`StyleSheet`] 级联引擎消费，保证运行时注入与静态样式完全同语义。

use std::collections::BTreeMap;
use std::fmt::Write;

use super::stylesheet::{CssError, StyleSheet};

/// 单条运行时规则。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CssInJsRule {
    selector: String,
    declarations: Vec<(String, String)>,
    media: Option<String>,
}

impl CssInJsRule {
    /// 规则选择器。
    #[must_use]
    pub fn selector(&self) -> &str {
        &self.selector
    }

    /// 规则声明。
    #[must_use]
    pub fn declarations(&self) -> &[(String, String)] {
        &self.declarations
    }

    /// 所属 `@media` 条件（无则为 `None`）。
    #[must_use]
    pub fn media(&self) -> Option<&str> {
        self.media.as_deref()
    }
}

/// 运行时样式表构建器（Naive UI `css-render` / CSS-in-JS 等价物）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CssInJs {
    rules: Vec<CssInJsRule>,
    vars: BTreeMap<String, String>,
}

impl CssInJs {
    /// 创建空构建器。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 声明全局 CSS 自定义属性（输出到 `:root`）。
    pub fn set_var(&mut self, name: &str, value: &str) -> &mut Self {
        self.vars.insert(name.to_owned(), value.to_owned());
        self
    }

    /// 插入一条普通规则。
    pub fn rule<I, K, V>(&mut self, selector: &str, declarations: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        self.rules.push(CssInJsRule {
            selector: selector.to_owned(),
            declarations: declarations
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            media: None,
        });
        self
    }

    /// 插入一条带 `@media` 条件的规则。
    pub fn media_rule<I, K, V>(&mut self, media: &str, selector: &str, declarations: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        self.rules.push(CssInJsRule {
            selector: selector.to_owned(),
            declarations: declarations
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
            media: Some(media.to_owned()),
        });
        self
    }

    /// 已插入的规则。
    #[must_use]
    pub fn rules(&self) -> &[CssInJsRule] {
        &self.rules
    }

    /// 生成的 CSS 文本。
    #[must_use]
    pub fn css(&self) -> String {
        let mut out = String::new();
        if !self.vars.is_empty() {
            out.push_str(":root {\n");
            for (name, value) in &self.vars {
                let _ = writeln!(out, "  {name}: {value};");
            }
            out.push_str("}\n");
        }
        for rule in &self.rules {
            if let Some(media) = &rule.media {
                let _ = writeln!(out, "@media {media} {{");
                Self::push_rule(&mut out, rule, "  ");
                out.push_str("}\n");
            } else {
                Self::push_rule(&mut out, rule, "");
            }
        }
        out
    }

    /// 把生成结果解析为可级联计算的 [`StyleSheet`]。
    ///
    /// # Errors
    /// 生成文本无法被 CSS 引擎解析时返回 [`CssError`]。
    pub fn parse(&self) -> Result<StyleSheet, CssError> {
        StyleSheet::parse(&self.css())
    }

    /// 生成稳定、可读的运行时类名（FNV-1a 截断，避免碰撞）。
    #[must_use]
    pub fn class_name(prefix: &str, key: &str) -> String {
        let mut hash: u32 = 0x811c_9dc5;
        for byte in key.as_bytes() {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        format!("apex-{prefix}-{hash:08x}")
    }

    fn push_rule(out: &mut String, rule: &CssInJsRule, indent: &str) {
        let _ = writeln!(out, "{indent}{} {{", rule.selector);
        for (property, value) in &rule.declarations {
            let _ = writeln!(out, "{indent}  {property}: {value};");
        }
        let _ = writeln!(out, "{indent}}}");
    }
}

#[cfg(test)]
mod tests {
    use super::CssInJs;

    #[test]
    fn renders_vars_rules_and_media_then_parses() -> Result<(), Box<dyn std::error::Error>> {
        let mut css = CssInJs::new();
        css.set_var("--apex-radius", "8px")
            .rule(
                ".btn",
                [
                    ("padding", "4px 8px"),
                    ("border-radius", "var(--apex-radius)"),
                ],
            )
            .media_rule("(min-width: 600px)", ".btn", [("padding", "8px 16px")]);
        let text = css.css();
        assert!(text.contains("--apex-radius: 8px"));
        assert!(text.contains("@media (min-width: 600px)"));
        let sheet = css
            .parse()
            .map_err(|e| format!("runtime css parses: {e:?}"))?;
        assert_eq!(sheet.rules().len(), 3);
        let name = CssInJs::class_name("button", "primary-state");
        assert!(name.starts_with("apex-button-"));
        assert_eq!(name, CssInJs::class_name("button", "primary-state"));
        Ok(())
    }
}
