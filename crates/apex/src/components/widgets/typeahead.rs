//! 列表键盘 typeahead 匹配（WAI-ARIA listbox typeahead 契约，见 §9.4 list/table 行为契约）。
//!
//! 连续键入的字符在超时窗口内累积为前缀缓冲区，从当前活动项之后环形查找首个
//! 前缀匹配项；缓冲区超时自动重置，单字符重复输入时循环选择下一个同前缀项。

/// 默认 typeahead 缓冲超时（毫秒）。
pub const DEFAULT_TYPEAHEAD_TIMEOUT_MS: u64 = 500;

/// 有界键盘 typeahead 状态机。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListTypeahead {
    buffer: String,
    last_input_ms: Option<u64>,
    timeout_ms: u64,
}

impl Default for ListTypeahead {
    fn default() -> Self {
        Self::new()
    }
}

impl ListTypeahead {
    /// 以默认 500ms 超时创建 typeahead 状态机。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buffer: String::new(),
            last_input_ms: None,
            timeout_ms: DEFAULT_TYPEAHEAD_TIMEOUT_MS,
        }
    }

    /// 以指定超时（毫秒，0 视为 1ms）创建 typeahead 状态机。
    #[must_use]
    pub const fn with_timeout(timeout_ms: u64) -> Self {
        Self {
            buffer: String::new(),
            last_input_ms: None,
            timeout_ms: if timeout_ms == 0 { 1 } else { timeout_ms },
        }
    }

    /// 当前超时窗口（毫秒）。
    #[must_use]
    pub const fn timeout_ms(&self) -> u64 {
        self.timeout_ms
    }

    /// 当前累积的前缀缓冲（小写）。
    #[must_use]
    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    /// 清空前缀缓冲与计时（失焦、Escape 或列表关闭时调用）。
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.last_input_ms = None;
    }

    /// 处理一个可打印字符按键，返回应激活的条目下标。
    ///
    /// - 超时窗口外的输入会先清空旧缓冲；
    /// - 多字符前缀无匹配时回退到单字符（最后键入字符）重新匹配；
    /// - 无任何匹配时返回 `None`，活动项保持不变；
    /// - 从 `current` 的下一项开始环形扫描，因此重复键入同一字符可循环选择。
    pub fn handle_char<S: AsRef<str>>(
        &mut self,
        ch: char,
        now_ms: u64,
        labels: &[S],
        current: Option<usize>,
    ) -> Option<usize> {
        if ch.is_control() || labels.is_empty() {
            return None;
        }
        let expired = self
            .last_input_ms
            .is_none_or(|last| now_ms.saturating_sub(last) > self.timeout_ms);
        if expired {
            self.buffer.clear();
        }
        let lower: String = ch.to_lowercase().collect();
        self.buffer.push_str(&lower);
        self.last_input_ms = Some(now_ms);

        if let Some(index) = find_prefix(labels, &self.buffer, current) {
            return Some(index);
        }
        if self.buffer.chars().count() > 1 {
            self.buffer.clone_from(&lower);
            return find_prefix(labels, &self.buffer, current);
        }
        None
    }
}

fn find_prefix<S: AsRef<str>>(labels: &[S], prefix: &str, current: Option<usize>) -> Option<usize> {
    let len = labels.len();
    let start = current.map_or(0, |index| (index + 1) % len);
    for offset in 0..len {
        let index = (start + offset) % len;
        let label = labels[index].as_ref().to_lowercase();
        if label.starts_with(prefix) {
            return Some(index);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accumulates_prefix_and_cycles_on_repeated_char() {
        let labels = ["Apple", "Apricot", "Banana", "Cherry"];
        let mut ta = ListTypeahead::new();
        assert_eq!(ta.handle_char('b', 0, &labels, None), Some(2));
        assert_eq!(ta.buffer(), "b");
        ta.reset();
        assert_eq!(ta.handle_char('a', 10, &labels, None), Some(0));
        assert_eq!(ta.handle_char('p', 20, &labels, Some(0)), Some(1));
        assert_eq!(ta.buffer(), "ap");
        // 重复同字符循环到下一个 a 开头项。
        ta.reset();
        assert_eq!(ta.handle_char('a', 100, &labels, Some(0)), Some(1));
        // 超时后重置缓冲。
        let mut ta2 = ListTypeahead::with_timeout(100);
        assert_eq!(ta2.handle_char('c', 0, &labels, None), Some(3));
        assert_eq!(ta2.handle_char('a', 500, &labels, Some(3)), Some(0));
        assert_eq!(ta2.buffer(), "a");
    }
}
