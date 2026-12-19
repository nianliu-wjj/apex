//! 组件级 CSS 变量与运行时主题重生成（Element Plus `--el-*` / Naive UI `--n-*` 等价）。

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::components::{ColorToken, Theme};

/// 组件作用域暴露的主题变量：`--apex-<component>-<name>`。
pub const COMPONENT_THEME_VARS: [(&str, ColorToken); 10] = [
    ("background", ColorToken::Surface),
    ("foreground", ColorToken::Text),
    ("primary", ColorToken::Action),
    ("primary-foreground", ColorToken::OnAction),
    ("muted", ColorToken::Subtle),
    ("muted-foreground", ColorToken::TextSecondary),
    ("border", ColorToken::Stroke),
    ("ring", ColorToken::Focus),
    ("danger", ColorToken::Danger),
    ("danger-foreground", ColorToken::DestructiveForeground),
];

/// 生成组件作用域 CSS 变量表；主题切换后重新调用即可完成运行时换肤。
#[must_use]
pub fn component_css_variables(component: &str, theme: Theme) -> BTreeMap<String, String> {
    COMPONENT_THEME_VARS
        .iter()
        .map(|(name, token)| {
            let color = theme.color(*token);
            (
                format!("--apex-{component}-{name}"),
                format!(
                    "#{:02x}{:02x}{:02x}",
                    color.red(),
                    color.green(),
                    color.blue()
                ),
            )
        })
        .collect()
}

/// 生成可直接注入的组件变量块 `.<component> { --apex-...: ...; }`。
#[must_use]
pub fn component_css_text(component: &str, theme: Theme) -> String {
    let mut out = format!(".{component} {{\n");
    for (name, value) in component_css_variables(component, theme) {
        let _ = writeln!(out, "  {name}: {value};");
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::{COMPONENT_THEME_VARS, component_css_text, component_css_variables};
    use crate::components::Theme;

    #[test]
    fn component_vars_follow_theme_and_stay_prefixed() {
        let light = component_css_variables("button", Theme::LIGHT);
        let dark = component_css_variables("button", Theme::DARK);
        assert_eq!(light.len(), COMPONENT_THEME_VARS.len());
        assert_eq!(dark.len(), COMPONENT_THEME_VARS.len());
        assert!(light.keys().all(|key| key.starts_with("--apex-button-")));
        assert_ne!(
            light["--apex-button-background"],
            dark["--apex-button-background"]
        );
        let text = component_css_text("card", Theme::LIGHT);
        assert!(text.starts_with(".card {"));
        assert!(text.contains("--apex-card-ring"));
    }
}
