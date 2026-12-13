# apex-js

QuickJS 引擎桥白名单 crate：受预算约束的 `JsRuntime`、两级沙箱硬化，以及与引擎无关的模块图 / 热更新状态机。

## 模块作用

NSH 的应用层用 JavaScript 编写，经 `rquickjs` 绑定在 QuickJS 上运行；Rust 侧负责 UI 与渲染。本 crate 承接这条通道，把引擎能力收敛成少量边界类型，避免 `rquickjs` 类型泄漏到上层。

- **依赖**：`apex-core`（workspace 依赖）、`rquickjs`、`thiserror`。
- **被依赖**：设计上由 `apex-app` 只用其公开类型消费（`lib.rs` 文档声明），当前仓库内尚无 crate 在 `Cargo.toml` 中声明依赖它。
- **安全边界**：QuickJS 是 C 库，绑定必然含 FFI，因此本 crate 是独立白名单 crate，与 `apex-windows` / `apex-macos` 对等。区别在于其 `Cargo.toml` 直接声明 `unsafe_code = "allow"`（而非 deny + 逐处 allow）；`src/` 目前**不含任何 `unsafe` 代码**，全部 FFI 被封装在 `rquickjs` 内部。

## 已实现功能

`runtime.rs`：

- `JsError`：`Runtime`、`Evaluation`、`Timeout(Duration)`、`OutOfMemory(usize)`、`InvalidLimits(String)` 五类错误。
- `JsLimits`：七项独立预算 —— `memory_bytes`、`stack_bytes`、`load_budget`、`call_budget`、`max_op_values`、`max_canvas_ops`、`max_nodes`；默认 256 MiB 堆 / 4 MiB 栈 / 10 s 加载 / 2 s 调用 / 800 万 op / 100 万画布操作 / 20 万节点。`standalone()` 除解释器栈外全部不限（`memory_bytes == 0` 表示堆不限）；`validate()` 拒绝零栈与零时间预算（`Duration::MAX` 除外）。
- `SandboxLevel::{Development, Hardened}`：`Hardened` 在 `with_options` 创建运行时后立即执行一次 `HARDEN_SCRIPT`，失败即拒绝创建。
- `JsValue::{Undefined, Null, Boolean, Number, String, Other}` 及 `as_str` / `as_f64` / `as_bool` / `is_nullish`；`Other` 只携带类型名，不持有 JS 引用。
- `JsRuntime::{new, with_options, limits, sandbox, evaluations, eval, eval_bundle, heap_used, runtime}`；`eval` 以 `call_budget` 计时，`eval_bundle` 以 `load_budget` 计时；`runtime()` 暴露底层 `&Runtime` 供安装原生模块。
- 堆/栈限制经 `Runtime::set_memory_limit` / `set_max_stack_size` 下发；异常文本含 `out of memory` 时归类为 `JsError::OutOfMemory`。

`module_graph.rs`：

- `normalize_module(base, name)`：裸名原样保留；仅 `./`、`../` 相对导入方所在目录展开；`../` 在目录到根或停在 `.` / `..` 段时停止上溯，不产生越界路径。
- `ModuleId`、`ModuleState`（`revision` / `kept` / `imports`）、`HotUpdate`（`rerun` / `propagated` / `removed` / `affected` / `is_empty`）；`ModuleGraph::{new, register, mark_fixed, get, len, is_empty, contains, apply_update}`，`fixed` 模块永不重跑也不传播。

## 实现原理

### 硬化顺序：先冻结原型，后删除 eval / Function

`HARDEN_SCRIPT` 注释写明了关键约束（`crates/apex-js/src/runtime.rs`）：

```rust
/// **顺序至关重要**：删除 `eval` 与 `Function` 会破坏同一上下文中后续脚本的编译，因此
/// 删除必须是脚本的最后一步；冻结必须在删除之前完成，否则冻结语句本身就编译失败。
```

原因是 QuickJS 编译任何后续脚本都依赖 `eval` / `Function` 这条内部路径；一旦删除，同一上下文里的**下一段脚本**就再也无法编译。因此必须把冻结 + 删除压成**一次**脚本求值：先 `Object.freeze` 十四个内建原型，最后才删除并置 `undefined`；拆成多次 `ctx.eval` 会在第一步之后直接失败。

```rust
const HARDEN_SCRIPT: &str = r#"
(function () {
  const prototypes = [
    Object.prototype, Array.prototype, Function.prototype, String.prototype,
    /* ... Number/Boolean/Symbol/RegExp/Promise/Map/Set/WeakMap/WeakSet/Date ... */
  ];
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
```

### 预算判定是「事后计时」，不是抢占式中断

```rust
fn eval_with_budget(&mut self, source: &str, budget: Duration) -> Result<JsValue, JsError> {
    let started = Instant::now();
    self.evaluations = self.evaluations.wrapping_add(1);
    let result = self.context.with(|ctx| evaluate(&ctx, source));
    // 预算检查在求值之后：QuickJS 的中断处理器需要线程级钩子，而 `rquickjs` 的
    // 公开接口不暴露它。这条路径因此是「事后判定」而不是「抢断」。
    if started.elapsed() > budget { return Err(JsError::Timeout(budget)); }
    result
}
```

`evaluate` 把 `rquickjs::Value` 按 undefined / null / bool / number / string / 其它类型名转换为 `JsValue`；`heap_used()` 因 `rquickjs` 未公开 `JS_ComputeMemoryUsage` 而恒定返回 `None`。

### 热更新传播的不动点算法

`ModuleGraph::apply_update` 分四步：

1. 先删除消失模块并记录 `removed`；
2. 以变化模块（剔除 `fixed`）与删除模块为触发源，迭代到不动点，把所有直接/间接导入方加入重跑集合；
3. 在集合内做 DFS 拓扑排序（被依赖者在前，环上按访问标记去重）；
4. 排序结果里属于 `changed` 的进 `rerun`，其余进 `propagated`，同时递增 `revision`。

```mermaid
flowchart TD
    A[changed / removed] --> B[删除 removed 模块]
    B --> C[初始化 triggers]
    C --> D{导入方闭包<br/>到不动点?}
    D -- 否 --> E[加入导入方]
    E --> D
    D -- 是 --> F[拓扑排序: 被依赖者在前]
    F --> G[递增 revision]
    G --> H[拆分 rerun / propagated / removed]
```

传播规则之所以包含**导入方**，是因为模块可能在求值时就读取了导出值（`const x = require('./a').value`），rolldown 的 CommonJS 工厂语义要求导入方重跑；`keep` 标记只保护顶层绑定身份（signal / navigator / context），不阻止重跑。

## 使用方式

```rust
use std::collections::BTreeSet;

use apex_js::{
    JsError, JsLimits, JsRuntime, JsValue, ModuleGraph, ModuleId, SandboxLevel, normalize_module,
};

fn run_js() -> Result<(), JsError> {
    // 生产构建：冻结原型并移除动态求值入口。
    let mut runtime = JsRuntime::with_options(JsLimits::default(), SandboxLevel::Hardened)?;
    assert_eq!(runtime.eval("40 + 2")?, JsValue::Number(42.0));
    assert_eq!(runtime.eval("String(typeof globalThis.eval)")?.as_str(), Some("undefined"));

    // 独立运行的应用：除栈外不限预算。
    let mut sandbox = JsRuntime::with_options(JsLimits::standalone(), SandboxLevel::Development)?;
    sandbox.eval_bundle("globalThis.state = { count: 0 };")?;

    // 模块解析与热更新：纯状态机，不持有 JS 值。
    let mut graph = ModuleGraph::new();
    let theme = ModuleId::new("app/theme");
    let ui = normalize_module("app/ui/panel", "../theme");
    assert_eq!(ui, theme);
    graph.register(theme.clone(), BTreeSet::new(), BTreeSet::new());
    graph.register(
        ModuleId::new("app/panel"),
        BTreeSet::new(),
        [theme.clone()].into_iter().collect(),
    );
    graph.mark_fixed(ModuleId::new("runtime"));
    let update = graph.apply_update(&[theme], &[]);
    assert_eq!(update.rerun().len(), 1);
    assert_eq!(update.propagated().len(), 1); // app/panel 被传播重跑
    Ok(())
}
```

## 已知限制

- 所有时间预算都是**求值后判定**，无法中断死循环脚本；超大内存分配只能依赖 QuickJS 自身的堆限制。
- `heap_used()` 恒为 `None`；`JsError::OutOfMemory` 携带的字节数恒为 `0`（QuickJS 异常文本不提供精确用量）。
- `ModuleGraph` 只是状态机：真正的模块工厂重跑、`keep` 绑定身份保持需要引擎适配层根据 `HotUpdate` 的列表实现；`SandboxLevel::Hardened` 不限制原生模块注册，`runtime()` 暴露的底层 `Runtime` 仍可被调用方扩展。

## 测试与校验

```sh
cargo test -p apex-js --all-targets
cargo clippy -p apex-js --all-targets -- -D warnings
```
