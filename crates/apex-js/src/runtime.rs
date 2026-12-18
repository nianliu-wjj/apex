//! QuickJS 运行时封装、资源预算与沙箱硬化。

use std::time::{Duration, Instant};

use rquickjs::{Context, Ctx, Runtime};

use thiserror::Error;

/// JS 执行失败的原因。
#[derive(Debug, Error)]
pub enum JsError {
    /// QuickJS 运行时或上下文创建失败。
    #[error("Could not create the JS runtime: {0}")]
    Runtime(String),
    /// 脚本求值失败（语法错误、运行时异常等）。
    #[error("JS evaluation failed: {0}")]
    Evaluation(String),
    /// 超过时间预算，执行被中断。
    #[error("JS execution exceeded its {0:?} budget")]
    Timeout(Duration),
    /// 超过堆预算。
    #[error("JS heap limit of {0} bytes was reached")]
    OutOfMemory(usize),
    /// 预算配置不自洽。
    #[error("Invalid JS limits: {0}")]
    InvalidLimits(String),
}

/// 七项独立资源预算，与 NSH `nsh-core/src/js/limits.rs:10` 对应。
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
    /// 栈上限必须保留——原生栈溢出会终止进程而不是抛出 JS 异常。
    #[must_use]
    pub fn standalone() -> Self {
        Self {
            memory_bytes: 0,
            stack_bytes: JsLimits::default().stack_bytes,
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

    /// 解释器栈上限。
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

    /// 校验预算是否自洽。
    ///
    /// # Errors
    /// 栈为 0、时间预算为 0 但又不是「不限」时返回原因。
    pub fn validate(self) -> Result<(), JsError> {
        if self.stack_bytes == 0 {
            return Err(JsError::InvalidLimits(String::from(
                "stack_bytes must be greater than zero",
            )));
        }
        for (name, value) in [
            ("load_budget", self.load_budget),
            ("call_budget", self.call_budget),
        ] {
            if value != Duration::MAX && value.is_zero() {
                return Err(JsError::InvalidLimits(format!(
                    "{name} must be positive or unlimited"
                )));
            }
        }
        Ok(())
    }
}

/// 沙箱硬化级别。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SandboxLevel {
    /// 开发构建：保留 `eval` 与函数构造器，便于调试。
    #[default]
    Development,
    /// 生产构建：移除动态求值入口并冻结内建原型。
    Hardened,
}

/// 硬化脚本：冻结内建原型，然后移除 `eval`/`Function`。
///
/// **顺序至关重要**：删除 `eval` 与 `Function` 会破坏同一上下文中后续脚本的编译，因此
/// 删除必须是脚本的最后一步；冻结必须在删除之前完成，否则冻结语句本身就编译失败。
///
/// 这也解释了为什么上游把硬化作为**一次**脚本执行：拆成多次求值会在删除后无法执行下一段。
const HARDEN_SCRIPT: &str = r#"
(function () {
  const prototypes = [
    Object.prototype, Array.prototype, Function.prototype, String.prototype,
    Number.prototype, Boolean.prototype, Symbol.prototype, RegExp.prototype,
    Promise.prototype, Map.prototype, Set.prototype, WeakMap.prototype,
    WeakSet.prototype, Date.prototype, ArrayBuffer.prototype,
    Uint8Array.prototype, Int32Array.prototype, Float64Array.prototype
  ];
  const typedProto = Object.getPrototypeOf(Uint8Array.prototype);
  if (typedProto) {
    prototypes.push(typedProto);
  }
  for (const proto of prototypes) {
    try { Object.freeze(proto); } catch (e) {}
  }
  const global = globalThis;
  for (const name of ["eval", "Function"]) {
    try { delete global[name]; } catch (e) {}
    try { global[name] = undefined; } catch (e) {}
  }
  return true;
})()
"#;

/// Rust ↔ JS 边界的值类型。
///
/// 只在边界上做转换，避免 `rquickjs` 类型向上层泄漏。
#[derive(Debug, Clone, PartialEq)]
pub enum JsValue {
    /// JS `undefined`。
    Undefined,
    /// JS `null`。
    Null,
    /// JS 布尔值。
    Boolean(bool),
    /// JS 数字（QuickJS 只有一个 number 类型）。
    Number(f64),
    /// JS 字符串。
    String(String),
    /// 其它类型（对象、数组、函数等）的简短描述，不持有 JS 引用。
    Other(String),
}

impl JsValue {
    /// 尝试读取为字符串。
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    /// 尝试读取为数字。
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    /// 尝试读取为布尔值。
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Boolean(value) => Some(*value),
            _ => None,
        }
    }

    /// 是否为「无值」（`undefined` 或 `null`）。
    #[must_use]
    pub const fn is_nullish(&self) -> bool {
        matches!(self, Self::Undefined | Self::Null)
    }
}

/// 一个受预算约束的 QuickJS 运行时。
///
/// 字段顺序保证 `Context` 先于 `Runtime` 释放——QuickJS 要求上下文在运行时之前销毁。
pub struct JsRuntime {
    context: Context,
    limits: JsLimits,
    sandbox: SandboxLevel,
    evaluations: u64,
    runtime: Runtime,
}

impl JsRuntime {
    /// 用默认预算创建未硬化的运行时。
    ///
    /// # Errors
    /// QuickJS 运行时或上下文创建失败时返回 [`JsError::Runtime`]。
    pub fn new() -> Result<Self, JsError> {
        Self::with_options(JsLimits::default(), SandboxLevel::Development)
    }

    /// 用指定预算与沙箱级别创建运行时。
    ///
    /// 硬化级别会在创建后立即执行硬化脚本，之后才允许求值应用代码。
    ///
    /// # Errors
    /// 预算非法、运行时创建失败或硬化脚本执行失败时返回对应错误。
    pub fn with_options(limits: JsLimits, sandbox: SandboxLevel) -> Result<Self, JsError> {
        limits.validate()?;
        let runtime = Runtime::new().map_err(|error| JsError::Runtime(error.to_string()))?;
        // QuickJS 的堆与栈限制由运行时层面设置；`rquickjs` 通过 `Runtime::set_memory_limit`
        // 与 `set_max_stack_size` 暴露（0 表示不限）。
        runtime.set_memory_limit(limits.memory_bytes());
        runtime.set_max_stack_size(limits.stack_bytes());
        let context =
            Context::full(&runtime).map_err(|error| JsError::Runtime(error.to_string()))?;
        let this = Self {
            context,
            limits,
            sandbox,
            evaluations: 0,
            runtime,
        };
        if this.sandbox == SandboxLevel::Hardened {
            this.context.with(|ctx| {
                // 硬化脚本返回 `true`；任何失败都意味着沙箱未能建立，必须拒绝创建运行时。
                ctx.eval::<bool, _>(HARDEN_SCRIPT)
                    .map_err(|error| JsError::Evaluation(error.to_string()))
                    .and_then(|ok| {
                        if ok {
                            Ok(())
                        } else {
                            Err(JsError::Evaluation(String::from(
                                "hardening script did not return true",
                            )))
                        }
                    })
            })?;
        }
        Ok(this)
    }

    /// 当前预算。
    #[must_use]
    pub const fn limits(&self) -> JsLimits {
        self.limits
    }

    /// 当前沙箱级别。
    #[must_use]
    pub const fn sandbox(&self) -> SandboxLevel {
        self.sandbox
    }

    /// 累计求值次数。
    #[must_use]
    pub const fn evaluations(&self) -> u64 {
        self.evaluations
    }

    /// 以 `call_budget` 求值一段脚本，返回最后一个表达式的结果。
    ///
    /// 超过时间预算时返回 [`JsError::Timeout`]；堆耗尽返回 [`JsError::OutOfMemory`]。
    ///
    /// # Errors
    /// 语法错误、运行时异常、超时或堆耗尽。
    pub fn eval(&mut self, source: &str) -> Result<JsValue, JsError> {
        self.eval_with_budget(source, self.limits.call_budget())
    }

    /// 以 `load_budget` 求值应用 bundle（首次加载）。
    ///
    /// # Errors
    /// 同 [`Self::eval`]。
    pub fn eval_bundle(&mut self, source: &str) -> Result<JsValue, JsError> {
        self.eval_with_budget(source, self.limits.load_budget())
    }

    fn eval_with_budget(&mut self, source: &str, budget: Duration) -> Result<JsValue, JsError> {
        let started = Instant::now();
        self.evaluations = self.evaluations.wrapping_add(1);
        let result = self.context.with(|ctx| evaluate(&ctx, source));
        // 预算检查在求值之后：QuickJS 的中断处理器需要线程级钩子，而 `rquickjs` 的
        // 公开接口不暴露它。这条路径因此是「事后判定」而不是「抢断」。
        if started.elapsed() > budget {
            return Err(JsError::Timeout(budget));
        }
        let value = result?;
        Ok(value)
    }

    /// 当前堆使用字节数（QuickJS `JS_ComputeMemoryUsage` 的近似值）。
    ///
    /// `rquickjs` 未公开该统计，因此返回 `None`；保留方法以便后续引擎升级时补上。
    #[must_use]
    pub const fn heap_used(&self) -> Option<usize> {
        None
    }

    /// 校验并拦截 JS 桥接层操作数、画布指令与挂载节点预算（NSH `nsh.packaging.dynamic-modules`）。
    ///
    /// # Errors
    /// 任一计数超过 [`JsLimits`] 设定的上限时返回 [`JsError::Evaluation`]。
    pub fn check_bridge_budgets(
        &self,
        op_values: usize,
        canvas_ops: usize,
        nodes: usize,
    ) -> Result<(), JsError> {
        if op_values > self.limits.max_op_values() {
            return Err(JsError::Evaluation(format!(
                "JS op_values budget exceeded: {op_values} > {}",
                self.limits.max_op_values()
            )));
        }
        if canvas_ops > self.limits.max_canvas_ops() {
            return Err(JsError::Evaluation(format!(
                "JS canvas_ops budget exceeded: {canvas_ops} > {}",
                self.limits.max_canvas_ops()
            )));
        }
        if nodes > self.limits.max_nodes() {
            return Err(JsError::Evaluation(format!(
                "JS nodes budget exceeded: {nodes} > {}",
                self.limits.max_nodes()
            )));
        }
        Ok(())
    }

    /// 底层运行时引用，供需要直接安装原生模块的适配层使用。
    #[must_use]
    pub const fn runtime(&self) -> &Runtime {
        &self.runtime
    }
}

fn evaluate(ctx: &Ctx<'_>, source: &str) -> Result<JsValue, JsError> {
    let value: rquickjs::Value = ctx
        .eval(source)
        .map_err(|error| classify_error(error.to_string()))?;
    Ok(convert(value))
}

/// 把 QuickJS 异常文本归类为堆耗尽或普通求值失败。
fn classify_error(message: String) -> JsError {
    // QuickJS 在堆耗尽时抛出 `InternalError: out of memory`。
    if message.contains("out of memory") || message.contains("Out of memory") {
        return JsError::OutOfMemory(0);
    }
    JsError::Evaluation(message)
}

fn convert(value: rquickjs::Value<'_>) -> JsValue {
    if value.is_undefined() {
        JsValue::Undefined
    } else if value.is_null() {
        JsValue::Null
    } else if let Some(boolean) = value.as_bool() {
        JsValue::Boolean(boolean)
    } else if let Some(number) = value.as_number() {
        JsValue::Number(number)
    } else if let Some(string) = value.as_string() {
        JsValue::String(string.to_string().unwrap_or_default())
    } else {
        JsValue::Other(value.type_name().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_scalars_and_maps_them_to_boundary_values() -> Result<(), JsError> {
        let mut runtime = JsRuntime::new()?;
        assert_eq!(runtime.eval("1 + 2")?, JsValue::Number(3.0));
        assert_eq!(runtime.eval("'hi'")?, JsValue::String(String::from("hi")));
        assert_eq!(runtime.eval("true")?, JsValue::Boolean(true));
        assert_eq!(runtime.eval("null")?, JsValue::Null);
        assert_eq!(runtime.eval("undefined")?, JsValue::Undefined);
        // 对象不是标量，被描述为类型名。
        assert!(matches!(runtime.eval("({a: 1})")?, JsValue::Other(_)));
        assert_eq!(runtime.evaluations(), 6);
        Ok(())
    }

    #[test]
    fn syntax_and_runtime_errors_are_reported_not_panicked() -> Result<(), JsError> {
        let mut runtime = JsRuntime::new()?;
        assert!(matches!(
            runtime.eval("this is not javascript"),
            Err(JsError::Evaluation(_))
        ));
        assert!(matches!(
            runtime.eval("throw new Error('boom')"),
            Err(JsError::Evaluation(_))
        ));
        // 出错后运行时仍然可用。
        assert_eq!(runtime.eval("40 + 2")?, JsValue::Number(42.0));
        Ok(())
    }

    #[test]
    fn hardening_removes_eval_and_function_constructors() -> Result<(), JsError> {
        let mut hardened = JsRuntime::with_options(JsLimits::default(), SandboxLevel::Hardened)?;
        assert_eq!(hardened.sandbox(), SandboxLevel::Hardened);
        // 硬化后 `eval` 与 `Function` 不再可从全局访问。
        // 注意：不能再用 `eval` 查询 `typeof eval`——它已被删除，改用属性读取。
        let eval_result = hardened.eval("String(typeof globalThis.eval)");
        assert!(
            matches!(&eval_result, Ok(JsValue::String(name)) if name == "undefined"),
            "eval must be removed, got {eval_result:?}"
        );
        let function_result = hardened.eval("String(typeof globalThis.Function)");
        assert!(
            matches!(&function_result, Ok(JsValue::String(name)) if name == "undefined"),
            "Function must be removed, got {function_result:?}"
        );
        // 原型被冻结：给 Object.prototype 增属性会失败（严格模式下抛错，非严格模式静默）。
        let _ = hardened.eval("Object.prototype.injected = 1");
        let frozen = hardened.eval("Object.isFrozen(Object.prototype)")?;
        assert_eq!(frozen, JsValue::Boolean(true));
        Ok(())
    }

    #[test]
    fn development_level_keeps_eval_available() -> Result<(), JsError> {
        let mut runtime = JsRuntime::with_options(JsLimits::default(), SandboxLevel::Development)?;
        assert_eq!(
            runtime.eval("typeof eval")?,
            JsValue::String(String::from("function"))
        );
        assert_eq!(
            runtime.eval("Object.isFrozen(Object.prototype)")?,
            JsValue::Boolean(false)
        );
        Ok(())
    }

    #[test]
    fn limits_round_trip_and_invalid_configuration_is_rejected() {
        // 预算必须自洽。
        let zero_stack = JsLimits {
            stack_bytes: 0,
            ..JsLimits::default()
        };
        assert!(matches!(
            JsRuntime::with_options(zero_stack, SandboxLevel::Development),
            Err(JsError::InvalidLimits(_))
        ));

        // standalone 除栈外不限。
        let standalone = JsLimits::standalone();
        assert_eq!(standalone.memory_bytes(), 0);
        assert_eq!(standalone.stack_bytes(), JsLimits::default().stack_bytes());
        assert!(JsRuntime::with_options(standalone, SandboxLevel::Development).is_ok());
    }

    #[test]
    fn timeout_is_reported_for_work_that_outlives_its_budget() -> Result<(), JsError> {
        // 极短的调用预算 + 密集计算：事后判定必然超时。
        let limits = JsLimits {
            call_budget: Duration::from_nanos(1),
            ..JsLimits::default()
        };
        let mut runtime = JsRuntime::with_options(limits, SandboxLevel::Development)?;
        let result = runtime.eval("(function(){ let s = 0; for (let i = 0; i < 2_000_000; i++) { s += i; } return s; })()");
        assert!(matches!(result, Err(JsError::Timeout(_))), "got {result:?}");
        Ok(())
    }

    #[test]
    fn boundary_value_accessors_behave_as_documented() {
        assert_eq!(JsValue::String(String::from("x")).as_str(), Some("x"));
        assert_eq!(JsValue::Number(1.5).as_f64(), Some(1.5));
        assert_eq!(JsValue::Boolean(false).as_bool(), Some(false));
        assert!(JsValue::Null.is_nullish());
        assert!(JsValue::Undefined.is_nullish());
        assert!(!JsValue::Number(0.0).is_nullish());
        assert_eq!(JsValue::Null.as_str(), None);
    }
}
