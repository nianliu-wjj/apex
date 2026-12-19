//! NSH `nsh-core/src/js/limits.rs` 与 `nsh-js/src/sandbox.rs` 对标：JS 运行时资源预算。
//!
//! 上游把「应用能消耗多少」建模为**七项独立预算**（`limits.rs:10`）：
//!
//! | 预算 | 作用 | 默认 |
//! | --- | --- | --- |
//! | `memory_bytes` | JS 堆字节数，用尽即停止 VM | 256 MB |
//! | `stack_bytes` | 解释器栈，深递归变成 `RangeError` 而非进程崩溃 | 4 MB（硬上限） |
//! | `load_budget` | 求值整个 bundle | 10 s |
//! | `call_budget` | 其它任何一次进入 JS（一个事件、一次列表绑定、一个定时器、一帧回调、微任务泵） | 2 s |
//! | `max_op_values` | 一次可排队的 op 数（驻留 Rust 内存，堆限制不覆盖） | 8,000,000 |
//! | `max_canvas_ops` | 单次画布绘制可记录的操作数 | 1,000,000 |
//! | `max_nodes` | core 保留的节点数（每节点可能带原生视图，内存不受堆限制约束） | 200,000 |
//!
//! 两条容易做错的语义：
//!
//! 1. **`standalone()` 不是「无限制」**：它把除 `stack_bytes` 外的全部预算设为无限，但
//!    `stack_bytes` 仍保持默认值——因为解释器栈溢出会让整个进程崩溃，这条限制必须永远存在。
//! 2. **`HostLimits::limits()` 的 `stack_bytes` 只能向下收紧**：宿主设置的值会被 `min` 到默认值，
//!    避免宿主把栈开到超过引擎线程可用空间而引发原生栈溢出。
//!
//! 本模块只表达预算与解析，不依赖具体 JS 引擎；引擎适配层据此设置堆、栈与中断处理器。

use std::time::Duration;

/// 七项独立资源预算。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsLimits {
    memory_bytes: usize,
    stack_bytes: usize,
    load_budget: Duration,
    call_budget: Duration,
    max_op_values: usize,
    max_canvas_ops: usize,
    max_nodes: usize,
}

impl Default for JsLimits {
    fn default() -> Self {
        Self {
            memory_bytes: 256 << 20,
            stack_bytes: 4 << 20,
            load_budget: Duration::from_secs(10),
            call_budget: Duration::from_secs(2),
            max_op_values: 8_000_000,
            max_canvas_ops: 1_000_000,
            max_nodes: 200_000,
        }
    }
}

impl JsLimits {
    /// 独立运行的应用：除解释器栈外全部不限。
    ///
    /// `stack_bytes` 保持默认值，因为原生栈溢出会终止进程而不是抛出 JS 异常。
    #[must_use]
    pub fn standalone() -> Self {
        let defaults = Self::default();
        Self {
            memory_bytes: 0,
            stack_bytes: defaults.stack_bytes,
            load_budget: Duration::MAX,
            call_budget: Duration::MAX,
            max_op_values: usize::MAX,
            max_canvas_ops: usize::MAX,
            max_nodes: usize::MAX,
        }
    }

    /// JS 堆上限；`0` 表示不限。
    #[must_use]
    pub const fn memory_bytes(self) -> usize {
        self.memory_bytes
    }

    /// 解释器栈上限；永远不应为 `0`。
    #[must_use]
    pub const fn stack_bytes(self) -> usize {
        self.stack_bytes
    }

    /// 求值 bundle 的时间预算。
    #[must_use]
    pub const fn load_budget(self) -> Duration {
        self.load_budget
    }

    /// 单次进入 JS 的时间预算。
    #[must_use]
    pub const fn call_budget(self) -> Duration {
        self.call_budget
    }

    /// 可排队的 op 数上限。
    #[must_use]
    pub const fn max_op_values(self) -> usize {
        self.max_op_values
    }

    /// 单次画布绘制可记录的操作上限。
    #[must_use]
    pub const fn max_canvas_ops(self) -> usize {
        self.max_canvas_ops
    }

    /// core 可保留的节点上限。
    #[must_use]
    pub const fn max_nodes(self) -> usize {
        self.max_nodes
    }

    /// 堆是否受限。
    #[must_use]
    pub const fn memory_limited(self) -> bool {
        self.memory_bytes != 0
    }

    /// 时间预算是否受限。
    #[must_use]
    pub fn time_limited(self) -> bool {
        // `Duration` 的相等比较不是 const，因此本方法不是 const fn。
        !(self.load_budget == Duration::MAX && self.call_budget == Duration::MAX)
    }

    /// 一组预算是否自洽。
    ///
    /// 拒绝 `stack_bytes == 0`（会让任何递归立即崩溃）与非有限的时间预算。
    ///
    /// # Errors
    /// 返回人类可读的不自洽原因。
    pub fn validate(self) -> Result<(), String> {
        if self.stack_bytes == 0 {
            return Err(String::from("stack_bytes must be greater than zero"));
        }
        for (name, value) in [
            ("load_budget", self.load_budget),
            ("call_budget", self.call_budget),
        ] {
            if value != Duration::MAX && value.is_zero() {
                return Err(format!("{name} must be positive or unlimited"));
            }
        }
        Ok(())
    }
}

/// 宿主为被嵌入应用设置的预算；未设置的项沿用默认值。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostJsLimits {
    memory_bytes: Option<usize>,
    stack_bytes: Option<usize>,
    load_budget: Option<Duration>,
    call_budget: Option<Duration>,
    max_nodes: Option<usize>,
}

impl HostJsLimits {
    /// 创建空覆盖（等价于全部使用默认值）。
    #[must_use]
    pub const fn new() -> Self {
        Self {
            memory_bytes: None,
            stack_bytes: None,
            load_budget: None,
            call_budget: None,
            max_nodes: None,
        }
    }

    /// 设置堆上限。
    #[must_use]
    pub const fn with_memory_bytes(mut self, bytes: usize) -> Self {
        self.memory_bytes = Some(bytes);
        self
    }

    /// 设置解释器栈上限。该值只会被向下收紧到默认值。
    #[must_use]
    pub const fn with_stack_bytes(mut self, bytes: usize) -> Self {
        self.stack_bytes = Some(bytes);
        self
    }

    /// 设置 bundle 求值预算。
    #[must_use]
    pub const fn with_load_budget(mut self, budget: Duration) -> Self {
        self.load_budget = Some(budget);
        self
    }

    /// 设置单次调用预算。
    #[must_use]
    pub const fn with_call_budget(mut self, budget: Duration) -> Self {
        self.call_budget = Some(budget);
        self
    }

    /// 设置节点上限。
    #[must_use]
    pub const fn with_max_nodes(mut self, nodes: usize) -> Self {
        self.max_nodes = Some(nodes);
        self
    }

    /// 解析为完整预算：默认值 + 已设置的覆盖。
    ///
    /// `stack_bytes` 被 `min` 到默认值——宿主不能把解释器栈开到超过引擎线程可用空间。
    #[must_use]
    pub fn limits(self) -> JsLimits {
        let defaults = JsLimits::default();
        JsLimits {
            memory_bytes: self.memory_bytes.unwrap_or(defaults.memory_bytes),
            stack_bytes: self.stack_bytes.map_or(defaults.stack_bytes, |bytes| {
                bytes.min(defaults.stack_bytes)
            }),
            load_budget: self.load_budget.unwrap_or(defaults.load_budget),
            call_budget: self.call_budget.unwrap_or(defaults.call_budget),
            max_nodes: self.max_nodes.unwrap_or(defaults.max_nodes),
            ..defaults
        }
    }

    /// 解析 `nsh run --limits` 的规格文本。
    ///
    /// 格式为逗号分隔的 `key=value`：
    /// - `memory` / `stack`：带 `KB`、`MB`、`GB` 后缀的大小；
    /// - `load` / `call`：带 `ms` 或 `s` 后缀的时间；
    /// - `nodes`：纯数字。
    ///
    /// # Errors
    /// 键未知、后缀缺失或数值非法时返回明确的错误文本。
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut limits = Self::new();
        for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (key, value) = pair
                .split_once('=')
                .ok_or_else(|| format!("`{pair}` is not `key=value`"))?;
            let key = key.trim();
            let value = value.trim();
            match key {
                "memory" => limits.memory_bytes = Some(parse_size(value)?),
                "stack" => limits.stack_bytes = Some(parse_size(value)?),
                "load" => limits.load_budget = Some(parse_duration(value)?),
                "call" => limits.call_budget = Some(parse_duration(value)?),
                "nodes" => {
                    limits.max_nodes = Some(
                        value
                            .parse::<usize>()
                            .map_err(|_| format!("`nodes={value}` is not a number"))?,
                    );
                }
                other => return Err(format!("unknown limit `{other}`")),
            }
        }
        Ok(limits)
    }
}

const KB: usize = 1 << 10;
const MB: usize = 1 << 20;
const GB: usize = 1 << 30;

fn parse_size(value: &str) -> Result<usize, String> {
    let (number, scale) = if let Some(number) = value.strip_suffix("KB") {
        (number, KB)
    } else if let Some(number) = value.strip_suffix("MB") {
        (number, MB)
    } else if let Some(number) = value.strip_suffix("GB") {
        (number, GB)
    } else {
        return Err(format!("`{value}` needs a KB, MB or GB suffix"));
    };
    let parsed: usize = number
        .trim()
        .parse()
        .map_err(|_| format!("`{value}` is not a size"))?;
    parsed
        .checked_mul(scale)
        .ok_or_else(|| format!("`{value}` is too large"))
}

fn parse_duration(value: &str) -> Result<Duration, String> {
    if let Some(number) = value.strip_suffix("ms") {
        let parsed: u64 = number
            .trim()
            .parse()
            .map_err(|_| format!("`{value}` is not a time"))?;
        return Ok(Duration::from_millis(parsed));
    }
    if let Some(number) = value.strip_suffix('s') {
        let parsed: u64 = number
            .trim()
            .parse()
            .map_err(|_| format!("`{value}` is not a time"))?;
        return Ok(Duration::from_secs(parsed));
    }
    Err(format!("`{value}` needs an ms or s suffix"))
}

/// 沙箱硬化级别。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SandboxLevel {
    /// 开发构建：`eval` 与函数构造器可用，原型可变，便于调试。
    #[default]
    Development,
    /// 生产构建：移除 `eval` 与函数构造器，并冻结共享原型。
    Hardened,
}

impl SandboxLevel {
    /// 是否应当移除动态求值入口。
    #[must_use]
    pub const fn removes_dynamic_eval(self) -> bool {
        matches!(self, Self::Hardened)
    }

    /// 是否应当冻结内建原型。
    #[must_use]
    pub const fn freezes_prototypes(self) -> bool {
        matches!(self, Self::Hardened)
    }

    /// 应当从全局对象中删除的名称。硬化时移除一切可构造代码的入口。
    #[must_use]
    pub fn removed_globals(self) -> &'static [&'static str] {
        match self {
            Self::Development => &[],
            Self::Hardened => &["eval", "Function"],
        }
    }

    /// 应当冻结的内建原型，与上游 `sandbox.rs` 的列表一致。
    #[must_use]
    pub const fn frozen_prototypes(self) -> &'static [&'static str] {
        match self {
            Self::Development => &[],
            Self::Hardened => &[
                "Object.prototype",
                "Array.prototype",
                "Function.prototype",
                "String.prototype",
                "Number.prototype",
                "Boolean.prototype",
                "Symbol.prototype",
                "RegExp.prototype",
                "Promise.prototype",
                "Map.prototype",
                "Set.prototype",
                "WeakMap.prototype",
                "WeakSet.prototype",
                "Date.prototype",
                "TypedArray.prototype",
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_upstream_numbers() {
        let limits = JsLimits::default();
        assert_eq!(limits.memory_bytes(), 256 << 20);
        assert_eq!(limits.stack_bytes(), 4 << 20);
        assert_eq!(limits.load_budget(), Duration::from_secs(10));
        assert_eq!(limits.call_budget(), Duration::from_secs(2));
        assert_eq!(limits.max_op_values(), 8_000_000);
        assert_eq!(limits.max_canvas_ops(), 1_000_000);
        assert_eq!(limits.max_nodes(), 200_000);
        assert!(limits.validate().is_ok());
    }

    #[test]
    fn standalone_is_unlimited_except_for_the_interpreter_stack() {
        let limits = JsLimits::standalone();
        // 除栈之外全部无限制。
        assert_eq!(limits.memory_bytes(), 0);
        assert!(!limits.memory_limited());
        assert_eq!(limits.load_budget(), Duration::MAX);
        assert_eq!(limits.call_budget(), Duration::MAX);
        assert_eq!(limits.max_op_values(), usize::MAX);
        assert_eq!(limits.max_canvas_ops(), usize::MAX);
        assert_eq!(limits.max_nodes(), usize::MAX);
        assert!(!limits.time_limited());
        // 栈必须保持默认值：原生栈溢出会终止进程。
        assert_eq!(limits.stack_bytes(), JsLimits::default().stack_bytes());
        assert!(limits.validate().is_ok());
    }

    #[test]
    fn host_limits_only_tighten_the_stack_and_keep_defaults_otherwise() {
        // 空覆盖 = 全部默认。
        assert_eq!(HostJsLimits::new().limits(), JsLimits::default());

        // 宿主把栈设得更大时被收紧到默认值。
        let widened = HostJsLimits::new().with_stack_bytes(64 << 20);
        assert_eq!(widened.limits().stack_bytes(), 4 << 20);
        // 更小时保留宿主的更严格值。
        let tightened = HostJsLimits::new().with_stack_bytes(1 << 20);
        assert_eq!(tightened.limits().stack_bytes(), 1 << 20);

        // 其它项按设置生效，未设置的保持默认。
        let custom = HostJsLimits::new()
            .with_memory_bytes(32 << 20)
            .with_load_budget(Duration::from_secs(3))
            .with_max_nodes(1000);
        let limits = custom.limits();
        assert_eq!(limits.memory_bytes(), 32 << 20);
        assert_eq!(limits.load_budget(), Duration::from_secs(3));
        assert_eq!(limits.max_nodes(), 1000);
        // 未设置项沿用默认。
        assert_eq!(limits.call_budget(), Duration::from_secs(2));
        assert_eq!(limits.max_canvas_ops(), 1_000_000);
    }

    #[test]
    fn limit_spec_parses_sizes_times_and_nodes() {
        let parsed = HostJsLimits::parse("memory=128MB, stack=1MB, load=5s, call=250ms, nodes=500")
            .unwrap_or_else(|_| unreachable!());
        let limits = parsed.limits();
        assert_eq!(limits.memory_bytes(), 128 << 20);
        assert_eq!(limits.stack_bytes(), 1 << 20);
        assert_eq!(limits.load_budget(), Duration::from_secs(5));
        assert_eq!(limits.call_budget(), Duration::from_millis(250));
        assert_eq!(limits.max_nodes(), 500);

        // KB / GB 后缀。
        let sizes = HostJsLimits::parse("memory=512KB").unwrap_or_else(|_| unreachable!());
        assert_eq!(sizes.limits().memory_bytes(), 512 * 1024);
        let gigabytes = HostJsLimits::parse("memory=1GB").unwrap_or_else(|_| unreachable!());
        assert_eq!(gigabytes.limits().memory_bytes(), 1 << 30);
    }

    #[test]
    fn malformed_specs_report_the_exact_problem() {
        assert!(HostJsLimits::parse("memory").is_err());
        assert!(HostJsLimits::parse("memory=128").is_err(), "missing suffix");
        assert!(HostJsLimits::parse("unknown=1MB").is_err());
        assert!(HostJsLimits::parse("load=5").is_err(), "missing time unit");
        assert!(HostJsLimits::parse("nodes=abc").is_err());
        // 空规格是合法的：全部使用默认值。
        assert_eq!(
            HostJsLimits::parse("").unwrap_or_else(|_| unreachable!()),
            HostJsLimits::new()
        );
        // 溢出被拒绝而不是静默截断。
        assert!(HostJsLimits::parse("memory=99999999999GB").is_err());
    }

    #[test]
    fn validation_rejects_zero_stack_and_zero_budgets() {
        // 零栈会让任何递归立即崩溃，必须被拒绝。
        let zero_stack = JsLimits {
            stack_bytes: 0,
            ..JsLimits::default()
        };
        assert!(zero_stack.validate().is_err());

        // 零时间预算同样非法（应当用 `Duration::MAX` 表达「不限」）。
        let zero_budget = JsLimits {
            call_budget: Duration::ZERO,
            ..JsLimits::default()
        };
        assert!(zero_budget.validate().is_err());

        // `standalone` 的无限预算不算「零」。
        assert!(JsLimits::standalone().validate().is_ok());
    }

    #[test]
    fn sandbox_hardening_removes_dynamic_eval_and_freezes_prototypes() {
        assert!(SandboxLevel::Development.removed_globals().is_empty());
        assert!(SandboxLevel::Development.frozen_prototypes().is_empty());
        assert!(!SandboxLevel::Development.removes_dynamic_eval());

        let hardened = SandboxLevel::Hardened;
        assert!(hardened.removes_dynamic_eval());
        assert!(hardened.freezes_prototypes());
        assert_eq!(hardened.removed_globals(), &["eval", "Function"]);
        // 上游冻结的原型列表必须全部包含。
        let frozen = hardened.frozen_prototypes();
        for required in [
            "Object.prototype",
            "Array.prototype",
            "Function.prototype",
            "RegExp.prototype",
            "Promise.prototype",
            "TypedArray.prototype",
        ] {
            assert!(frozen.contains(&required), "missing {required}");
        }
        assert_eq!(frozen.len(), 15);
    }
}
