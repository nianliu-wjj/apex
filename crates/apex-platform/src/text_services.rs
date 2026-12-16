//! 平台文本服务契约（拼写检查、自动纠错、系统文本替换表，#91）。

use std::collections::BTreeMap;

use crate::services::ServiceError;

/// 单条拼写/语法诊断条目（UTF-16 偏移对齐原生 IME / 编辑器协议）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellIssue {
    range_utf16: (u32, u32),
    word: String,
    suggestions: Vec<String>,
}

impl SpellIssue {
    /// 构造拼写诊断条目。
    #[must_use]
    pub fn new(range_utf16: (u32, u32), word: impl Into<String>, suggestions: Vec<String>) -> Self {
        Self {
            range_utf16,
            word: word.into(),
            suggestions,
        }
    }

    /// 源文本中的 UTF-16 起止范围。
    #[must_use]
    pub const fn range_utf16(&self) -> (u32, u32) {
        self.range_utf16
    }

    /// 被标记的原词。
    #[must_use]
    pub fn word(&self) -> &str {
        &self.word
    }

    /// 候选纠错建议列表。
    #[must_use]
    pub fn suggestions(&self) -> &[String] {
        &self.suggestions
    }
}

/// 平台级文本服务（拼写检查、自动纠错、文本替换）。
pub trait TextServices: Send + Sync {
    /// 检查一段文本中的拼写问题并返回建议。
    fn check(&self, text: &str, lang: &str) -> Vec<SpellIssue>;

    /// 开关自动纠错。
    ///
    /// # Errors
    /// 平台不支持时返回 [`ServiceError::Unsupported`]。
    fn set_autocorrect(&mut self, enabled: bool) -> Result<(), ServiceError>;

    /// 读取系统级快捷文本替换表（如 `"omw"` → `"On my way!"`）。
    fn text_replacements(&self) -> Vec<(String, String)>;
}

/// 无头确定性文本服务实现（用于测试右键拼写建议与文本替换）。
#[derive(Debug, Default, Clone)]
pub struct HeadlessTextServices {
    autocorrect: bool,
    misspellings: BTreeMap<String, Vec<String>>,
    replacements: Vec<(String, String)>,
}

impl HeadlessTextServices {
    /// 注册一个已知错词及其建议列表。
    pub fn add_misspelling(&mut self, word: impl Into<String>, suggestions: Vec<String>) {
        self.misspellings
            .insert(word.into().to_ascii_lowercase(), suggestions);
    }

    /// 注册一条快捷文本替换规则。
    pub fn add_replacement(&mut self, trigger: impl Into<String>, expansion: impl Into<String>) {
        self.replacements.push((trigger.into(), expansion.into()));
    }

    /// 当前自动纠错是否启用。
    #[must_use]
    pub const fn autocorrect_enabled(&self) -> bool {
        self.autocorrect
    }
}

impl TextServices for HeadlessTextServices {
    fn check(&self, text: &str, _lang: &str) -> Vec<SpellIssue> {
        let mut issues = Vec::new();
        let mut utf16_pos = 0u32;
        let mut word_start_utf16 = 0u32;
        let mut word_buf = String::new();

        for ch in text.chars() {
            if ch.is_alphabetic() {
                if word_buf.is_empty() {
                    word_start_utf16 = utf16_pos;
                }
                word_buf.push(ch);
            } else if !word_buf.is_empty() {
                let lower = word_buf.to_ascii_lowercase();
                if let Some(sugs) = self.misspellings.get(&lower) {
                    issues.push(SpellIssue::new(
                        (word_start_utf16, utf16_pos),
                        word_buf.clone(),
                        sugs.clone(),
                    ));
                }
                word_buf.clear();
            }
            utf16_pos = utf16_pos.saturating_add(ch.len_utf16() as u32);
        }
        if !word_buf.is_empty() {
            let lower = word_buf.to_ascii_lowercase();
            if let Some(sugs) = self.misspellings.get(&lower) {
                issues.push(SpellIssue::new(
                    (word_start_utf16, utf16_pos),
                    word_buf,
                    sugs.clone(),
                ));
            }
        }
        issues
    }

    fn set_autocorrect(&mut self, enabled: bool) -> Result<(), ServiceError> {
        self.autocorrect = enabled;
        Ok(())
    }

    fn text_replacements(&self) -> Vec<(String, String)> {
        self.replacements.clone()
    }
}

/// 平台默认文本服务壳：在尚未接入系统拼写 FFI（NSSpellChecker / ISpellChecker / Hunspell）
/// 时诚实返回空检查与 `ServiceError::Unsupported`（遵循 `guides/SCOPE.md` 边界）。
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeTextServices;

impl TextServices for NativeTextServices {
    fn check(&self, _text: &str, _lang: &str) -> Vec<SpellIssue> {
        Vec::new()
    }

    fn set_autocorrect(&mut self, _enabled: bool) -> Result<(), ServiceError> {
        Err(ServiceError::Unsupported("text_services.set_autocorrect"))
    }

    fn text_replacements(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_text_services_detects_utf16_spell_issues_and_replacements() {
        let mut svc = HeadlessTextServices::default();
        svc.add_misspelling("teh", vec![String::from("the")]);
        svc.add_replacement("omw", "On my way!");
        assert!(svc.set_autocorrect(true).is_ok());
        assert!(svc.autocorrect_enabled());

        let issues = svc.check("Hello teh world", "en-US");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].range_utf16(), (6, 9));
        assert_eq!(issues[0].word(), "teh");
        assert_eq!(issues[0].suggestions(), &["the"]);
        assert_eq!(svc.text_replacements().len(), 1);

        let mut native = NativeTextServices;
        assert!(native.check("teh", "en-US").is_empty());
        assert!(matches!(
            native.set_autocorrect(true),
            Err(ServiceError::Unsupported(_))
        ));
    }
}
