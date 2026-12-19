//! 应用层 QuickJS 沙箱宿主桥接（feature `js-runtime`，消除 `apex-js` 孤立状态，P1-3）。

use apex::js::{JsError, JsLimits, JsRuntime, JsValue, SandboxLevel};

use crate::app::commands::{CommandError, CommandRegistry};

/// 受资源预算与硬化沙箱约束的应用层 JS 宿主。
pub struct JsAppHost {
    runtime: JsRuntime,
}

impl JsAppHost {
    /// 以硬化沙箱与给定预算初始化 JS 宿主（默认禁用 `eval` 与 `Function` 构造器）。
    ///
    /// # Errors
    /// 当底层 QuickJS 运行时创建失败时返回 [`JsError`]。
    pub fn hardened(limits: JsLimits) -> Result<Self, JsError> {
        let runtime = JsRuntime::with_options(limits, SandboxLevel::Hardened)?;
        Ok(Self { runtime })
    }

    /// 在沙箱内求值一段脚本并返回结构化 [`JsValue`]。
    ///
    /// # Errors
    /// 脚本语法错误、运行时异常或超出资源预算时返回 [`JsError`]。
    pub fn eval(&mut self, source: &str) -> Result<JsValue, JsError> {
        self.runtime.eval(source)
    }

    /// 执行脚本，将其字符串结果作为命令 ID 派发至 [`CommandRegistry`]。
    ///
    /// # Errors
    /// 脚本执行失败或目标命令不存在/不可执行时返回错误说明。
    pub fn eval_and_dispatch(
        &mut self,
        source: &str,
        commands: &CommandRegistry,
    ) -> Result<String, String> {
        let val = self.runtime.eval(source).map_err(|e| e.to_string())?;
        let JsValue::String(command_id) = val else {
            return Err(String::from("JS script must return a command id string"));
        };
        commands
            .execute(&command_id)
            .map_err(|e: CommandError| e.to_string())?;
        Ok(command_id)
    }
}
