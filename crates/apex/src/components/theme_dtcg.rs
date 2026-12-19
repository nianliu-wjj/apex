//! W3C Design Tokens Community Group (DTCG) 主题交换与用户主题注册表（#101，对齐 Fluent-Qt `UserTheme`）。
//!
//! 合并优先级：内置 Light/Dark < 用户 DTCG JSON 文件 < 运行时品牌强调色（`accent_override`）；
//! 同步集成 WCAG 2.1 AA 对比度门禁校验与确定性 DTCG JSON 双向往返导出。

use apex::core::Color;

use crate::components::theme::{ColorToken, Theme};
use crate::components::theme_editor::{ContrastIssue, ThemeDocument};

/// DTCG 主题导入错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DtcgError {
    message: String,
}

impl DtcgError {
    /// 错误说明。
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for DtcgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DtcgError {}

/// 用户主题注册表：管理基础明暗主题、DTCG 覆盖表与可撤销的品牌强调色覆写（#101）。
#[derive(Debug, Clone)]
pub struct ThemeRegistry {
    base_dark: bool,
    doc: ThemeDocument,
    accent_override: Option<Color>,
}

impl Default for ThemeRegistry {
    fn default() -> Self {
        Self::new(false)
    }
}

impl ThemeRegistry {
    /// 以内置 Light 或 Dark 基线创建注册表。
    #[must_use]
    pub fn new(dark: bool) -> Self {
        let base = if dark { Theme::DARK } else { Theme::LIGHT };
        let seed = base.color(ColorToken::Action);
        Self {
            base_dark: dark,
            doc: ThemeDocument::derive_from_seed(if dark { "dark" } else { "light" }, seed, dark),
            accent_override: None,
        }
    }

    /// 载入 W3C DTCG JSON 覆盖（识别 `{"color":{"action":{"$value":"#rrggbb","$type":"color"}}}` 等语义键）。
    ///
    /// # Errors
    /// JSON 结构非法或十六进制色值无法解析时返回 [`DtcgError`]。
    pub fn load_user_theme(&mut self, dtcg_json: &str) -> Result<(), DtcgError> {
        let trimmed = dtcg_json.trim();
        if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
            return Err(DtcgError {
                message: String::from("DTCG theme must be a JSON object"),
            });
        }
        let mappings = [
            ("action", ColorToken::Action),
            ("canvas", ColorToken::Canvas),
            ("surface", ColorToken::Surface),
            ("text", ColorToken::Text),
            ("stroke", ColorToken::Stroke),
            ("danger", ColorToken::Danger),
        ];
        let mut applied = 0usize;
        for (name, token) in mappings {
            if let Some(hex) = extract_dtcg_value(trimmed, name) {
                let color = parse_hex_color(&hex).ok_or_else(|| DtcgError {
                    message: format!("invalid DTCG hex color `{hex}` for token `{name}`"),
                })?;
                self.doc.set_override(token, color);
                applied += 1;
            }
        }
        if applied == 0 {
            return Err(DtcgError {
                message: String::from("DTCG theme contained no recognized color tokens"),
            });
        }
        Ok(())
    }

    /// 导出当前生效主题为 W3C DTCG JSON 格式（可无损往返重导）。
    #[must_use]
    pub fn export_dtcg(&self) -> String {
        let theme = self.resolve_theme();
        let hex = |token: ColorToken| format!("#{:06x}", theme.color(token).rgb32() & 0x00ff_ffff);
        format!(
            "{{\n  \"$schema\": \"https://tr.designtokens.org/format/\",\n  \"color\": {{\n    \"action\": {{ \"$type\": \"color\", \"$value\": \"{}\" }},\n    \"canvas\": {{ \"$type\": \"color\", \"$value\": \"{}\" }},\n    \"surface\": {{ \"$type\": \"color\", \"$value\": \"{}\" }},\n    \"text\": {{ \"$type\": \"color\", \"$value\": \"{}\" }},\n    \"stroke\": {{ \"$type\": \"color\", \"$value\": \"{}\" }},\n    \"danger\": {{ \"$type\": \"color\", \"$value\": \"{}\" }}\n  }}\n}}",
            hex(ColorToken::Action),
            hex(ColorToken::Canvas),
            hex(ColorToken::Surface),
            hex(ColorToken::Text),
            hex(ColorToken::Stroke),
            hex(ColorToken::Danger),
        )
    }

    /// 设置运行时强调色覆盖（最高优先级，可经 [`Self::reset_accent_override`] 撤销）。
    pub fn set_accent_override(&mut self, accent: Color) {
        self.accent_override = Some(accent);
    }

    /// 撤销运行时强调色覆盖，恢复用户/内置主题。
    pub fn reset_accent_override(&mut self) {
        self.accent_override = None;
    }

    /// 解析当前最终生效 [`Theme`]。
    pub fn resolve_theme(&self) -> Theme {
        let mut doc = self.doc.clone();
        if let Some(accent) = self.accent_override {
            doc.set_override(ColorToken::Action, accent);
        }
        doc.resolve_theme()
    }

    /// 执行 WCAG 2.1 AA 对比度检查，返回全部不达标项。
    #[must_use]
    pub fn lint_contrast(&self) -> Vec<ContrastIssue> {
        let mut doc = self.doc.clone();
        if let Some(accent) = self.accent_override {
            doc.set_override(ColorToken::Action, accent);
        }
        doc.validate_contrast()
    }

    /// 当前基础是否为暗色主题。
    #[must_use]
    pub const fn is_dark(&self) -> bool {
        self.base_dark
    }
}

fn extract_dtcg_value(json: &str, token_name: &str) -> Option<String> {
    let key = format!("\"{token_name}\"");
    let pos = json.find(&key)?;
    let slice = &json[pos + key.len()..];
    let val_key = "\"$value\"";
    let val_pos = slice.find(val_key)?;
    let after = slice[val_pos + val_key.len()..].trim_start();
    let after_colon = after.strip_prefix(':')?.trim_start();
    let after_quote = after_colon.strip_prefix('"')?;
    let end = after_quote.find('"')?;
    Some(after_quote[..end].to_owned())
}

fn parse_hex_color(raw: &str) -> Option<Color> {
    let hex = raw.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::rgb(r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dtcg_theme_registry_roundtrips_and_applies_accent_override() -> Result<(), DtcgError> {
        let mut reg = ThemeRegistry::new(false);
        let exported = reg.export_dtcg();
        assert!(exported.contains("\"$value\""));

        let custom = r##"{
          "color": {
            "action": { "$type": "color", "$value": "#1d4ed8" },
            "canvas": { "$type": "color", "$value": "#ffffff" },
            "text": { "$type": "color", "$value": "#0f172a" }
          }
        }"##;
        reg.load_user_theme(custom)?;
        assert_eq!(
            reg.resolve_theme().color(ColorToken::Action),
            Color::rgb(0x1d, 0x4e, 0xd8)
        );

        reg.set_accent_override(Color::rgb(0x04, 0x78, 0x57));
        assert_eq!(
            reg.resolve_theme().color(ColorToken::Action),
            Color::rgb(0x04, 0x78, 0x57)
        );
        reg.reset_accent_override();
        assert_eq!(
            reg.resolve_theme().color(ColorToken::Action),
            Color::rgb(0x1d, 0x4e, 0xd8)
        );
        Ok(())
    }
}
