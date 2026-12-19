//! 显示期文字大小写变换。
//!
//! 与 [`apex::text::TextDecoration`] 并列：两者都只影响**显示**，不改变可访问名与
//! 提交值。`aria-label` / 屏幕阅读器读到的始终是原始文本，输入框提交的也始终是
//! 用户输入的原始字符——这与 CSS `text-transform` 的语义一致。

/// 显示期大小写变换。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextTransform {
    /// 保持原样。
    #[default]
    None,
    /// 全部转大写（`uppercase`）。
    Uppercase,
    /// 全部转小写（`lowercase`）。
    Lowercase,
    /// 每个以空白分隔的词首字母大写（`capitalize`）。
    Capitalize,
}

impl TextTransform {
    /// 对 `text` 应用变换。
    ///
    /// 返回值借用了输入（`None` 时零分配），只有真正变换时才分配新字符串。
    #[must_use]
    pub fn apply(self, text: &str) -> std::borrow::Cow<'_, str> {
        use std::borrow::Cow;
        match self {
            Self::None => Cow::Borrowed(text),
            Self::Uppercase => Cow::Owned(text.to_uppercase()),
            Self::Lowercase => Cow::Owned(text.to_lowercase()),
            Self::Capitalize => {
                let mut out = String::with_capacity(text.len());
                let mut at_word_start = true;
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        at_word_start = true;
                        out.push(ch);
                    } else if at_word_start {
                        out.extend(ch.to_uppercase());
                        at_word_start = false;
                    } else {
                        out.push(ch);
                    }
                }
                Cow::Owned(out)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_borrows_without_allocating() {
        let text = "Hello World";
        let out = TextTransform::None.apply(text);
        assert!(matches!(out, std::borrow::Cow::Borrowed(_)));
        assert_eq!(out, text);
    }

    #[test]
    fn upper_and_lower_cover_non_ascii() {
        assert_eq!(TextTransform::Uppercase.apply("straße"), "STRASSE");
        assert_eq!(TextTransform::Lowercase.apply("ÄÖÜ"), "äöü");
        // 希腊字母也走 Unicode 大小写映射。
        assert_eq!(TextTransform::Uppercase.apply("αβγ"), "ΑΒΓ");
    }

    #[test]
    fn capitalize_upper_cases_each_word_start() {
        assert_eq!(
            TextTransform::Capitalize.apply("hello world of apex"),
            "Hello World Of Apex"
        );
        // 前导与被折叠的多个空白保持原样。
        assert_eq!(
            TextTransform::Capitalize.apply("  multi   space"),
            "  Multi   Space"
        );
        // 已经大写的词不再改变。
        assert_eq!(TextTransform::Capitalize.apply("ABC def"), "ABC Def");
    }

    #[test]
    fn empty_input_is_handled() {
        assert_eq!(TextTransform::Uppercase.apply(""), "");
        assert_eq!(TextTransform::Capitalize.apply(""), "");
    }
}
