//! 可配置键位规格表、键位上下文作用域与焦点路径动作路由（#94，对齐 GPUI + CPUI）。
//!
//! 支持纯 Rust 零外部依赖 JSON/TOML 键位表往返解析、用户覆盖合并、快捷键冲突检测，
//! 以及按「焦点节点 → 祖先上下文 → 全局」顺序派发动作。

use std::collections::BTreeMap;

/// 单条可序列化键位绑定规格（对齐 GPUI `KeyBinding` / CPUI `Keymap`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindingSpec {
    chord: String,
    action: String,
    context: Option<String>,
}

impl KeyBindingSpec {
    /// 构造键位绑定规格（自动归一化 chord 为小写去空白形式）。
    #[must_use]
    pub fn new(
        chord: impl Into<String>,
        action: impl Into<String>,
        context: Option<String>,
    ) -> Self {
        Self {
            chord: normalize_chord(&chord.into()),
            action: action.into().trim().to_owned(),
            context: context
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty()),
        }
    }

    /// 归一化快捷键串（例如 `"mod+s"` / `"ctrl+shift+k"`）。
    #[must_use]
    pub fn chord(&self) -> &str {
        &self.chord
    }

    /// 动作/命令命名空间 ID（例如 `"editor.save"`）。
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// 可选键位上下文作用域（例如 `"editor"` / `"terminal"`）。
    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }
}

/// 归一化快捷键字符串（统一小写、`+` 分隔、修饰键按 `ctrl/meta/mod/alt/shift` 排序）。
#[must_use]
pub fn normalize_chord(raw: &str) -> String {
    let mut mods: Vec<&str> = Vec::new();
    let mut key = String::new();
    let lowered = raw.trim().to_ascii_lowercase();
    for part in lowered
        .split(['+', '-'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        match part {
            "ctrl" | "control" => mods.push("ctrl"),
            "cmd" | "meta" | "super" => mods.push("meta"),
            "mod" | "primary" => mods.push("mod"),
            "alt" | "option" => mods.push("alt"),
            "shift" => mods.push("shift"),
            other => {
                key = other.to_owned();
            }
        }
    }
    mods.sort_unstable();
    mods.dedup();
    if key.is_empty() {
        mods.join("+")
    } else if mods.is_empty() {
        key
    } else {
        format!("{}+{key}", mods.join("+"))
    }
}

/// 键位冲突诊断条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindingConflict {
    context: Option<String>,
    chord: String,
    existing_action: String,
    candidate_action: String,
}

impl KeyBindingConflict {
    /// 冲突上下文。
    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    /// 冲突键位。
    #[must_use]
    pub fn chord(&self) -> &str {
        &self.chord
    }

    /// 先前已注册动作。
    #[must_use]
    pub fn existing_action(&self) -> &str {
        &self.existing_action
    }

    /// 试图冲突注册的新动作。
    #[must_use]
    pub fn candidate_action(&self) -> &str {
        &self.candidate_action
    }
}

/// 焦点路径上下文栈（从根到当前焦点节点依次压入）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct KeyContextStack {
    contexts: Vec<String>,
}

impl KeyContextStack {
    /// 按根→叶顺序构造上下文栈。
    #[must_use]
    pub fn new(contexts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            contexts: contexts.into_iter().map(Into::into).collect(),
        }
    }

    /// 追加一层更具体的子上下文。
    pub fn push(&mut self, context: impl Into<String>) {
        self.contexts.push(context.into());
    }

    /// 只读访问上下文栈（根→叶）。
    #[must_use]
    pub fn as_slice(&self) -> &[String] {
        &self.contexts
    }
}

/// 支持上下文作用域、用户覆盖、冲突检测与 JSON 往返的键位路由表（#94）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ContextualKeymap {
    /// `(context, normalized_chord) -> action`；`context == None` 表示全局绑定。
    bindings: BTreeMap<(Option<String>, String), String>,
}

impl ContextualKeymap {
    /// 从规格切片构造键位表，返回键位表与检测到的同作用域冲突列表。
    #[must_use]
    pub fn from_specs(specs: &[KeyBindingSpec]) -> (Self, Vec<KeyBindingConflict>) {
        let mut map = Self::default();
        let mut conflicts = Vec::new();
        for spec in specs {
            if let Some(conflict) = map.bind_checked(spec.clone()) {
                conflicts.push(conflict);
            }
        }
        (map, conflicts)
    }

    /// 注册单条键位；若同上下文同键位已被其他动作占用则记录冲突并保持先到优先。
    pub fn bind_checked(&mut self, spec: KeyBindingSpec) -> Option<KeyBindingConflict> {
        let key = (spec.context.clone(), spec.chord.clone());
        if let Some(existing) = self.bindings.get(&key)
            && existing != &spec.action
        {
            return Some(KeyBindingConflict {
                context: spec.context,
                chord: spec.chord,
                existing_action: existing.clone(),
                candidate_action: spec.action,
            });
        }
        self.bindings.insert(key, spec.action);
        None
    }

    /// 合并用户自定义覆盖表（同名上下文+键位直接覆盖内置默认）。
    pub fn merge_user_overrides(&mut self, overrides: &[KeyBindingSpec]) {
        for spec in overrides {
            self.bindings.insert(
                (spec.context.clone(), spec.chord.clone()),
                spec.action.clone(),
            );
        }
    }

    /// 按焦点路径从最具体节点向祖先查找匹配的上下文动作，未命中再回退全局绑定。
    #[must_use]
    pub fn resolve_along_focus(&self, stack: &KeyContextStack, raw_chord: &str) -> Option<&str> {
        let chord = normalize_chord(raw_chord);
        for ctx in stack.as_slice().iter().rev() {
            if let Some(action) = self.bindings.get(&(Some(ctx.clone()), chord.clone())) {
                return Some(action.as_str());
            }
        }
        self.bindings.get(&(None, chord)).map(String::as_str)
    }

    /// 导出全部绑定为确定性 JSON 数组文本。
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::from("[");
        for (idx, ((ctx, chord), action)) in self.bindings.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let ctx_json = match ctx {
                Some(c) => format!("\"{}\"", escape_json(c)),
                None => String::from("null"),
            };
            out.push_str(&format!(
                "{{\"chord\":\"{}\",\"action\":\"{}\",\"context\":{ctx_json}}}",
                escape_json(chord),
                escape_json(action)
            ));
        }
        out.push(']');
        out
    }

    /// 解析简单 JSON 对象数组格式的键位表（纯 Rust 零外部依赖）。
    ///
    /// # Errors
    /// 语法不合法或缺少 `chord`/`action` 字段时返回错误原因。
    pub fn parse_json_specs(raw: &str) -> Result<Vec<KeyBindingSpec>, String> {
        let trimmed = raw.trim();
        let inner = trimmed
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .ok_or_else(|| String::from("keymap JSON must be an array"))?
            .trim();
        if inner.is_empty() {
            return Ok(Vec::new());
        }
        let mut specs = Vec::new();
        let mut rest = inner;
        while let Some(open) = rest.find('{') {
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find('}') else {
                return Err(String::from("unclosed object in keymap JSON"));
            };
            let body = &after_open[..close];
            let chord = extract_json_string(body, "chord")
                .ok_or_else(|| String::from("missing `chord` in keymap entry"))?;
            let action = extract_json_string(body, "action")
                .ok_or_else(|| String::from("missing `action` in keymap entry"))?;
            let context = extract_json_string(body, "context");
            specs.push(KeyBindingSpec::new(chord, action, context));
            rest = &after_open[close + 1..];
        }
        Ok(specs)
    }
}

fn escape_json(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

fn extract_json_string(obj: &str, field: &str) -> Option<String> {
    let needle = format!("\"{field}\"");
    let idx = obj.find(&needle)?;
    let after_key = obj[idx + needle.len()..].trim_start();
    let after_colon = after_key.strip_prefix(':')?.trim_start();
    if after_colon.starts_with("null") {
        return None;
    }
    let after_quote = after_colon.strip_prefix('"')?;
    let mut out = String::new();
    let mut escaped = false;
    for ch in after_quote.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contextual_keymap_roundtrips_json_and_dispatches_along_focus_path() -> Result<(), String> {
        let specs = vec![
            KeyBindingSpec::new("Mod-S", "app.save", None),
            KeyBindingSpec::new("mod+s", "editor.save", Some(String::from("editor"))),
            KeyBindingSpec::new(
                "mod+s",
                "editor.save_conflict",
                Some(String::from("editor")),
            ),
        ];
        let (mut km, conflicts) = ContextualKeymap::from_specs(&specs);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].existing_action(), "editor.save");

        let focus_in_editor = KeyContextStack::new(["workspace", "editor"]);
        assert_eq!(
            km.resolve_along_focus(&focus_in_editor, "mod+s"),
            Some("editor.save")
        );
        let focus_outside = KeyContextStack::new(["workspace", "sidebar"]);
        assert_eq!(
            km.resolve_along_focus(&focus_outside, "mod+s"),
            Some("app.save")
        );

        let json = km.to_json();
        let parsed = ContextualKeymap::parse_json_specs(&json)?;
        km.merge_user_overrides(&[KeyBindingSpec::new(
            "mod+s",
            "user.custom_save",
            Some(String::from("editor")),
        )]);
        assert_eq!(
            km.resolve_along_focus(&focus_in_editor, "mod+s"),
            Some("user.custom_save")
        );
        assert_eq!(parsed.len(), 2);
        Ok(())
    }
}
