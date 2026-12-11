# Pinia 4.1.0：选项式 store 补丁、动态工厂与动作差分

2026-12-11，参考 `docs/ui-docs/REA-ATLAS.md` §47。官方 `pinia@4.1.0`、`vue@3.5.34`，Node 24.18.0 / npm 11.18.0，生产模式。Pinia 归档 SHA-256：`477f623ece3d61e452f091618917cbdcf0a97851b0954181fbd1964181745204`。

[参考探针](probe-options-patch.mjs)和 Apex 的 `pinia_options_patch` 测试执行同样的 6 步：初始状态、对象补丁、函数补丁、重置、空对象补丁、空函数补丁。[参考结果](options-patch.tsv)含每步的状态和通知；核对嵌套普通对象合并、列表和字符串集合替换、删除字段、保留未在初始状态声明的字段，以及每次补丁对 `sync` / `post` 订阅各派发一次。重置以函数补丁通知订阅者。修复前，Apex 合并集合、静默保留被删除键、重置时清除额外字段，均与参考不同。

[动作探针](probe-actions.mjs)与 `pinia_actions` 逐行核对 [9 步参考输出](actions.tsv)：订阅拿到名称、参数及当前 store；同步成功、错误和嵌套调用各自注册并去重 `after` / `onError`；两个尚未结算的动作以相反顺序结算；销毁作用域和显式取消不撤销已挂到进行中调用的钩子；派发中删除还未运行的订阅、追加新订阅，会按插入顺序跳过和访问它们。Apex 另测旧 `run_action` 的桩与时间线，以及丢弃待定 Rust future 不发结算通知。

新增 [动态工厂探针](probe-state-factory.mjs) 在生产、开发模式各通过 [22 场景完整官方结果](state-factory.tsv)；先核验冻结归档的 SHA-256/SHA-512、版本和安装的 `package.json`/`dist/pinia.js`/`dist/pinia.d.ts` 摘要。场景包括首次构造与同一 Pinia 实例复用、不同实例、预存非空/空 root state 跳过首次工厂、每次 `$reset` 重跑工厂、浅嵌套替换、保留工厂遗漏的旧键与额外键、无工厂/空工厂仍派发一次函数补丁、工厂抛错和恢复。旧两份 fixture 保持不变。

新增 [工厂副作用探针](probe-state-factory-effects.mjs) 在两个模式各通过 [7 场景官方结果](state-factory-effects.tsv)。工厂读取当前状态并执行 `$patch(object)`，自身通知先于外层 reset；写入后抛错保留已发生的写入和自身通知，外层不额外重置或通知。工厂内部再次 `$reset` 时，内层先提交/通知，外层随后浅赋值自己的返回结果；工厂总调用数为 3 时最终 count 为外层的 2。没有把工厂约定为纯函数。

原生 `ReactiveStore::new_with_state_factory(graph, name, initial_state, factory)` 已落地：`None` 首次运行工厂；`Some(initial_state)`（包括空 map）首次跳过工厂；之后每次 `reset()` 都在任何内部字段借用和 reactive batch 前重跑工厂。既有 `new` 继续恢复固定构造默认值。reset 逐字段浅赋值，已有 Signal 保持连接，额外字段保留，嵌套值整体替换，成功时派发一次 `PatchFunction`；原生 panic 原样传播，工厂已执行的副作用不回滚。

`pinia_state_factory` 新增四个原生测试全部通过：官方 22 场景中可映射的 21 场景前四列、构造 panic 的同一 payload、7 场景副作用完整五列、旧 `new` 与 `define_lazy → store → reset_all` 实际调用链。工厂和惰性实例分别计数，验证全局 reset 不创建未使用的 store、重跑已创建 store 的 state 工厂且不重新创建实例。2026-12-11 Windows 的 apex-app 全目标/全功能测试为 **78 通过、0 失败、1 忽略**（含新增 4/4）；唯一忽略是既有 `router_complexity::nested_alias_link_resolution` 本机计时探针。全目标 Clippy `-D warnings`、工作区 `cargo fmt --all -- --check` 均通过。

原始验证记录已提交到 [state-factory-checks](state-factory-checks/verification.json)：`cargo-test-all-targets.txt`、`cargo-clippy-all-targets.txt`、`cargo-fmt-check.txt`，以及两模式的 `official-state-factory.*.tsv` / `official-state-factory-effects.*.tsv`。摘要文件记录命令退出码、通过/忽略数量与源码和日志摘要。它们仅验证上述功能和代码质量，不替代独立原生性能验收；此前工作区全量测试不含本次工厂改动。

官方 `first-error` 行完整保留：首次 state 工厂抛错前，实例已经注册到 `pinia._s`；root state 尚不存在，随后同 `useStore` 返回半成品实例且不重跑工厂。这项需要共享 root-state/注册生命周期实现，原生 21 场景投影显式排除，单独验证构造 panic 不能代替它。fixture 的 JS `this`、对象身份等细节列没有通过注入常量来伪装原生兼容；原生使用真实 Signal 和 Rc 注册实例断言。

新增探针使用已安装的冻结参考，且须保留 `target/reference/latest-2026-12-11/ecosystem/pinia-4.1.0.tgz`：

```powershell
node evidence/parity/pinia/probe-state-factory.mjs target/reference/pinia-4.1.0 production
node evidence/parity/pinia/probe-state-factory.mjs target/reference/pinia-4.1.0 development
node evidence/parity/pinia/probe-state-factory-effects.mjs target/reference/pinia-4.1.0 production
node evidence/parity/pinia/probe-state-factory-effects.mjs target/reference/pinia-4.1.0 development
cargo test --locked -j 1 -p apex-app --all-features --test pinia_state_factory --test pinia_options_patch --test pinia_actions --test v4_store_bus_router
```

```powershell
$p = (New-Item -ItemType Directory -Force target/reference/pinia-4.1.0-rerun).FullName
npm pack --ignore-scripts --pack-destination $p pinia@4.1.0
$pkg = Join-Path $p 'pinia-4.1.0.tgz'
$hex = (Get-FileHash -Algorithm SHA512 -LiteralPath $pkg).Hash
$actual = 'sha512-' + [Convert]::ToBase64String([Convert]::FromHexString($hex))
if ($actual -cne 'sha512-+5/HMuVjYQfKlCD5xQ7zfXn1xUzYFEa7pd0DQK5SaMfZCaFRTHlaH/c02N1FoGOdlzSiwf5EOPgJx//1QDw6gw==') { throw 'Pinia archive integrity mismatch' }
npm install --ignore-scripts --no-audit --no-fund --prefix $p --save-exact $pkg vue@3.5.34 @vue/devtools-api@8.2.1 nostics@1.2.0
$env:NODE_ENV = 'production'
node evidence/parity/pinia/probe-options-patch.mjs $p > "$p/options-patch.tsv"
git diff --no-index --ignore-cr-at-eol evidence/parity/pinia/options-patch.tsv "$p/options-patch.tsv"
node evidence/parity/pinia/probe-actions.mjs $p > "$p/actions.tsv"
git diff --no-index --ignore-cr-at-eol evidence/parity/pinia/actions.tsv "$p/actions.tsv"
cargo test --locked -p apex-app --all-features --test pinia_options_patch --test pinia_actions
```

**上述补丁、动作与动态工厂原生差分通过；完整 Pinia 生态未通过。** 这里只比对补丁通知，不证明直接写入的监听时序。原生 `StoreValue::Map` 表示普通记录而非 JS `Map`；集合元素限字符串，已取出的原生信号在字段被删除后断开。原生动作参数只读，钩子在进入动作前登记，异步动作在首次 poll 时启动、按 Rust `Result` 结算；并不模拟 JavaScript Promise 的自动调度、钩子抛异常、Vue 当前作用域或动态对象语义。Setup store、`$dispose` 与共享根状态、SSR hydration、插件、HMR、开发工具及 Vue/TS 集成仍待验收。新的初始快照是本地值，不完成上述注册表或 hydration；现有 `HydrationPolicy` 仅按字符串键过滤，尚未接入此工厂。
