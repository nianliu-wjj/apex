//! 掩码文本输入组件（#98，对齐 CPUI `masked text input`）。
//!
//! 支持电话、日期、金额、证件等受控格式：自动跳过字面量分隔符、粘贴清洗、退格跨字面量、
//! 非法字符拒绝、IME 组合态保护（组合中不截断/破坏掩码）与无障碍格式化值播报。

use crate::components::tw::TailwindStyle;
use crate::components::{ColorToken, Element, UiConfig};

/// 掩码槽位允许的字符类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharClass {
    /// 仅 ASCII 数字 `'0'..='9'`。
    Digit,
    /// 仅 ASCII 字母。
    Alpha,
    /// 字母或数字。
    AlphaNum,
    /// 任意非控制字符。
    Any,
}

impl CharClass {
    /// 判断给定字符是否满足类别约束。
    #[must_use]
    pub fn matches(self, ch: char) -> bool {
        match self {
            Self::Digit => ch.is_ascii_digit(),
            Self::Alpha => ch.is_ascii_alphabetic(),
            Self::AlphaNum => ch.is_ascii_alphanumeric(),
            Self::Any => !ch.is_control(),
        }
    }
}

/// 掩码模板中的单个记号。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskToken {
    /// 固定字面量分隔符（如 `'-'` / `'/'` / `'('`）。
    Literal(char),
    /// 可输入槽位。
    Slot {
        /// 允许的字符类别。
        class: CharClass,
        /// 是否可选。
        optional: bool,
    },
}

/// 掩码输入规格（电话/日期/金额/证件等）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskSpec {
    tokens: Vec<MaskToken>,
    placeholder: char,
    prefix: Option<String>,
    suffix: Option<String>,
}

impl MaskSpec {
    /// 从模式串快速构造掩码规格：`9`=数字、`A`=字母、`*`=字母数字，其余为字面量。
    #[must_use]
    pub fn from_pattern(pattern: &str, placeholder: char) -> Self {
        let tokens = pattern
            .chars()
            .map(|ch| match ch {
                '9' => MaskToken::Slot {
                    class: CharClass::Digit,
                    optional: false,
                },
                'A' => MaskToken::Slot {
                    class: CharClass::Alpha,
                    optional: false,
                },
                '*' => MaskToken::Slot {
                    class: CharClass::AlphaNum,
                    optional: false,
                },
                lit => MaskToken::Literal(lit),
            })
            .collect();
        Self {
            tokens,
            placeholder,
            prefix: None,
            suffix: None,
        }
    }

    /// 预设：北美/通用电话 `(999) 999-9999`。
    #[must_use]
    pub fn phone() -> Self {
        Self::from_pattern("(999) 999-9999", '_')
    }

    /// 预设：ISO 日期 `9999-99-99`。
    #[must_use]
    pub fn iso_date() -> Self {
        Self::from_pattern("9999-99-99", '_')
    }

    /// 预设：证件/卡号分组 `9999-9999-9999-9999`。
    #[must_use]
    pub fn card_number() -> Self {
        Self::from_pattern("9999-9999-9999-9999", '_')
    }

    /// 设置固定前缀（例如货币符号 `"$"`）。
    #[must_use]
    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// 设置固定后缀（例如 `"%"`）。
    #[must_use]
    pub fn with_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    /// 槽位总数。
    #[must_use]
    pub fn slot_count(&self) -> usize {
        self.tokens
            .iter()
            .filter(|t| matches!(t, MaskToken::Slot { .. }))
            .count()
    }
}

/// 掩码输入状态机。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskedInputState {
    spec: MaskSpec,
    raw: Vec<char>,
    ime_composing: bool,
}

impl MaskedInputState {
    /// 用指定掩码规格初始化空状态。
    #[must_use]
    pub const fn new(spec: MaskSpec) -> Self {
        Self {
            spec,
            raw: Vec::new(),
            ime_composing: false,
        }
    }

    /// 标记是否处于 IME 组合态（组合中拒绝破坏性过滤）。
    pub fn set_ime_composing(&mut self, composing: bool) {
        self.ime_composing = composing;
    }

    /// 输入单个字符；若字符不匹配下一槽位类别或已满则返回 `false`。
    pub fn push_char(&mut self, ch: char) -> bool {
        if self.ime_composing {
            return false;
        }
        let Some(class) = self.next_slot_class() else {
            return false;
        };
        if !class.matches(ch) {
            return false;
        }
        self.raw.push(ch);
        true
    }

    /// 粘贴整段文本：自动剥离非法字面量与无关字符，按槽位顺序填入合法字符。
    pub fn paste(&mut self, text: &str) -> usize {
        if self.ime_composing {
            return 0;
        }
        let mut accepted = 0usize;
        for ch in text.chars() {
            if self.push_char(ch) {
                accepted += 1;
            }
        }
        accepted
    }

    /// 退格删除最后一个已填入槽位字符（自动跨过固定字面量分隔符）。
    pub fn backspace(&mut self) -> Option<char> {
        self.raw.pop()
    }

    /// 当前是否已填满全部必填槽位。
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.spec
            .tokens
            .iter()
            .filter(|t| {
                matches!(
                    t,
                    MaskToken::Slot {
                        optional: false,
                        ..
                    }
                )
            })
            .count()
            <= self.raw.len()
    }

    /// 返回纯原始槽位字符（不含字面量分隔符与前后缀）。
    #[must_use]
    pub fn raw_value(&self) -> String {
        self.raw.iter().collect()
    }

    /// 返回面向显示与无障碍播报的完整格式化字符串（含前后缀与占位符）。
    #[must_use]
    pub fn formatted(&self) -> String {
        let mut out = String::new();
        if let Some(pre) = &self.spec.prefix {
            out.push_str(pre);
        }
        let mut raw_idx = 0usize;
        for tok in &self.spec.tokens {
            match tok {
                MaskToken::Literal(c) => out.push(*c),
                MaskToken::Slot { .. } => {
                    if let Some(&ch) = self.raw.get(raw_idx) {
                        out.push(ch);
                        raw_idx += 1;
                    } else {
                        out.push(self.spec.placeholder);
                    }
                }
            }
        }
        if let Some(suf) = &self.spec.suffix {
            out.push_str(suf);
        }
        out
    }

    fn next_slot_class(&self) -> Option<CharClass> {
        let target_slot = self.raw.len();
        let mut seen = 0usize;
        for tok in &self.spec.tokens {
            if let MaskToken::Slot { class, .. } = tok {
                if seen == target_slot {
                    return Some(*class);
                }
                seen += 1;
            }
        }
        None
    }
}

/// 渲染掩码文本输入视图（含格式化值与无障碍播报标签）。
pub fn masked_input_view(label: &str, state: &MaskedInputState, config: &UiConfig) -> Element {
    masked_input_view_interactive(label, state, config, |_| {})
}

/// 完整交互式掩码文本输入框：使用真实 `Element::text_input` 接收键盘/粘贴/IME 驱动 `MaskedInputState`。
pub fn masked_input_view_interactive(
    label: &str,
    state: &MaskedInputState,
    config: &UiConfig,
    on_input: impl Fn(String) + 'static,
) -> Element {
    let display = state.formatted();
    Element::text_input(label, std::rc::Rc::<str>::from(display.as_str()), on_input)
        .height(38.0)
        .border_1(if state.is_complete() {
            ColorToken::Action
        } else {
            ColorToken::Stroke
        })
        .rounded_md()
        .accessibility_label(format!("{label}: {display}"))
        .theme(config.theme())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masked_input_handles_phone_date_currency_card_paste_backspace_and_ime() {
        // 1. 电话掩码 + 粘贴清洗 + 退格跳过字面量。
        let mut phone = MaskedInputState::new(MaskSpec::phone());
        assert_eq!(phone.paste("+1 (415) 555-0199"), 10);
        assert_eq!(phone.formatted(), "(141) 555-5019");
        assert!(phone.is_complete());
        assert_eq!(phone.backspace(), Some('9'));
        assert!(!phone.is_complete());

        // 2. 日期掩码拒绝字母。
        let mut date = MaskedInputState::new(MaskSpec::iso_date());
        assert!(!date.push_char('a'));
        assert_eq!(date.paste("2026-12-16"), 8);
        assert_eq!(date.formatted(), "2026-12-16");

        // 3. 金额带前缀 + IME 组合态保护。
        let mut money =
            MaskedInputState::new(MaskSpec::from_pattern("999.99", '0').with_prefix("$"));
        money.set_ime_composing(true);
        assert!(!money.push_char('5'));
        money.set_ime_composing(false);
        assert_eq!(money.paste("12345"), 5);
        assert_eq!(money.formatted(), "$123.45");

        // 4. 卡号分组。
        let mut card = MaskedInputState::new(MaskSpec::card_number());
        assert_eq!(card.paste("4111 2222 3333 4444"), 16);
        assert_eq!(card.formatted(), "4111-2222-3333-4444");
    }
}
