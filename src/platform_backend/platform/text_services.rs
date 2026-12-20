//! 平台文本服务契约（拼写检查、自动纠错、系统文本替换表，#91）。

use std::collections::BTreeMap;

use crate::platform::services::ServiceError;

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

/// 系统提示音类型（对齐 #86：macOS `NSBeep`/`NSSound`、Windows `MessageBeep`、Linux 铃声/视觉闪屏）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertSoundKind {
    /// 默认系统提示音。
    #[default]
    Default,
    /// 警告提示音。
    Warning,
    /// 错误提示音。
    Error,
}

/// 平台系统提示音服务契约（#86，尊重系统静音与无障碍视觉提示偏好）。
pub trait AlertSoundService: Send + Sync {
    /// 播放一次系统提示音。
    ///
    /// # Errors
    /// 当当前环境禁止声音输出或缺少原生音频提示后端时返回 [`ServiceError::Unsupported`]。
    fn play_alert(&mut self, kind: AlertSoundKind) -> Result<(), ServiceError>;
}

/// 无头确定性提示音记录器（用于测试验证输入边界触发的声反馈）。
#[derive(Debug, Default, Clone)]
pub struct HeadlessAlertSound {
    played: Vec<AlertSoundKind>,
    muted: bool,
}

impl HeadlessAlertSound {
    /// 静音开关（静音时仍记录 0 次真实发声）。
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// 已触发的提示音历史。
    #[must_use]
    pub fn played(&self) -> &[AlertSoundKind] {
        &self.played
    }
}

impl AlertSoundService for HeadlessAlertSound {
    fn play_alert(&mut self, kind: AlertSoundKind) -> Result<(), ServiceError> {
        if !self.muted {
            self.played.push(kind);
        }
        Ok(())
    }
}

/// 三平台原生提示音服务：Windows 走 `apex_desktop::windows::play_system_beep` (`MessageBeep`)，
/// macOS 走 `osascript -e 'beep'`，Linux 走 `canberra-gtk-play`（不可用时诚实返回 `Unsupported`）；
/// 支持静音/勿扰开关。
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeAlertSound {
    muted: bool,
}

impl NativeAlertSound {
    /// 构造默认未静音的原生提示音服务。
    #[must_use]
    pub const fn new() -> Self {
        Self { muted: false }
    }

    /// 配置静音/勿扰模式（开启后 `play_alert` 静默跳过真实发声）。
    #[must_use]
    pub const fn with_muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// 是否处于静音/勿扰状态。
    #[must_use]
    pub const fn is_muted(self) -> bool {
        self.muted
    }
}

impl AlertSoundService for NativeAlertSound {
    fn play_alert(&mut self, kind: AlertSoundKind) -> Result<(), ServiceError> {
        if self.muted {
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        {
            let code = match kind {
                AlertSoundKind::Default => 0x0000_0000,
                AlertSoundKind::Error => 0x0000_0010,
                AlertSoundKind::Warning => 0x0000_0030,
            };
            if crate::windows::play_system_beep(code) {
                Ok(())
            } else {
                Err(ServiceError::Failed {
                    service: "alert_sound.play_alert",
                    detail: String::from("Win32 MessageBeep returned FALSE"),
                })
            }
        }
        #[cfg(target_os = "macos")]
        {
            let _ = kind;
            match std::process::Command::new("osascript")
                .args(["-e", "beep"])
                .status()
            {
                Ok(s) if s.success() => Ok(()),
                Ok(s) => Err(ServiceError::Failed {
                    service: "alert_sound.play_alert",
                    detail: format!("osascript beep exit {s}"),
                }),
                Err(err) => Err(ServiceError::Failed {
                    service: "alert_sound.play_alert",
                    detail: err.to_string(),
                }),
            }
        }
        #[cfg(target_os = "linux")]
        {
            let (event_id, fallback_sound) = match kind {
                AlertSoundKind::Default => (
                    "message",
                    "/usr/share/sounds/freedesktop/stereo/message.oga",
                ),
                AlertSoundKind::Warning => (
                    "dialog-warning",
                    "/usr/share/sounds/freedesktop/stereo/dialog-warning.oga",
                ),
                AlertSoundKind::Error => (
                    "dialog-error",
                    "/usr/share/sounds/freedesktop/stereo/dialog-error.oga",
                ),
            };
            if std::process::Command::new("canberra-gtk-play")
                .args(["-i", event_id])
                .status()
                .is_ok_and(|s| s.success())
            {
                return Ok(());
            }
            if std::path::Path::new(fallback_sound).is_file()
                && std::process::Command::new("paplay")
                    .arg(fallback_sound)
                    .status()
                    .is_ok_and(|s| s.success())
            {
                return Ok(());
            }
            Err(ServiceError::Unsupported("alert_sound.play_alert"))
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
        {
            let _ = kind;
            Err(ServiceError::Unsupported("alert_sound.play_alert"))
        }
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
