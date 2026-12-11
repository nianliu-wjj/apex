# mitt · 3.0.1 同步派发复核

**状态：官方发布包的 CJS、ESM、UMD Node 分支均通过原 38 行差分；新增 19 行边界探针通过。Apex 的既有原生差分沿用同一份 38 行 fixture，本阶段仅运行 Node 和静态核对，没有重新编译或执行 Rust。TypeScript 类型检查、浏览器入口及完整 JS 对象接口仍待验收。**

截至 `2026-12-11` 的稳定版基线是 npm `mitt@3.0.1`，发布于 `2023-07-04T17:31:47.638Z`，官方仓库 `developit/mitt` 的 npm `gitHead` 为 `b240473b5707857ba2c6a8e6d707c28d1e39da49`。发布归档 SHA-256 为 `2ef69c669574ad5b86fdb8b30aed8c8c1705931f19a68bc4b1b234c6d26d7306`，npm SHA-512 integrity、全部十个发布文件摘要及原 fixture 摘要见 [`release-3.0.1.json`](release-3.0.1.json)。

Atlas §48 原参考为发布后的 `6b41670516ed8e8b738612f60491995470aa63b3`（`3.0.1-1-g6b41670`）。历史源码 ZIP SHA-256 为 `306bc684fafb991ceff63212e352589e22f890a9d4e357a352c4d4bcfe0ff374`。发布包三个 sourcemap 的 `sourcesContent` 均指向 `../src/index.ts`，内容摘要均为 `1536a2dd71d64785d811076beee6d970583ca555dd34ce839face641a200054b`，与历史源码逐字相同。因此保留原 [`probe.mjs`](probe.mjs) 和 [`dispatch.txt`](dispatch.txt)，以新增入口核对实际发布文件，避免把发布后 commit 当作稳定版身份。

| 官方 3.0.1 可观察契约 | Apex 当前实现与证据 |
| --- | --- |
| `mitt(all?)` 保留预置 `Map` 身份；`all` 可直接增删键和处理器数组 | `Mitt::with_registry`、克隆与 `all()` 共享原有 `Rc<RefCell<IndexMap>>`；38 行覆盖注入、顺序、追加和 `clear` |
| 精确键区分大小写，字符串原型名和不同 symbol 不冲突 | 泛型 `K` 的相等与哈希由调用方提供；38 行覆盖 `Ready`/`ready`、`constructor` 和同显示名不同身份的键。Rust 测试的 symbol 是身份键模型，并非 JS symbol 互操作 |
| `on` 可重复注册并追加到当前列表；`off(type, handler)` 只删首个同一函数；未找到是无操作 | `Rc` 指针身份与首个匹配删除一致；38 行覆盖精确和通配重复、未知回调和未知键 |
| `off(type)` 替换为新的空数组，不删地图键、不清空仍被外部引用的旧数组 | 原生实现保留键和插入顺序，替换为新列表；38 行验证旧列表身份。新增探针验证正在运行的旧快照继续执行，重入读取新空列表 |
| `emit` 同步执行，忽略返回值和 Promise；异常立即中止并向调用者抛出 | 原生同步回调返回 `Result`，`Err` 原样中止，panic 不拦截；38 行验证两阶段中止和错误对象身份。新增探针确认官方返回 `undefined`、不等待 Promise |
| 精确阶段先读取并浅拷贝处理器列表；精确阶段结束后才读取并浅拷贝通配列表 | 原生两阶段分别查注册表和克隆列表，进入回调前释放借用；38 行覆盖增删、立即重入和两阶段变化；新增探针覆盖通配重入与精确阶段 `all.clear()` |
| 当前阶段的快照不受之后增删影响；重入立即使用最新注册表；精确阶段可改变本次通配阶段 | 原生静态实现一致，既有 38 行提供已执行证据。清空地图后当前精确快照仍继续，后续通配阶段消失；新增 19 行仅为官方复现，未新增 Rust 执行 |
| 省略 payload 与显式 `undefined` 等值；精确回调仍收到一个参数，通配回调收到两个；`null`、`0`、`false`、空字符串原样传递 | 原生 `Option<V>` 可表示省略值/空值模型，共享载荷地址和修改由 38 行覆盖；JS 参数个数、`undefined` 与 `null` 的区分需要适配层，不能由原生函数签名直接验收 |
| `on`/`off`/`emit` 闭包捕获创建时的地图，不依赖 `this`；方法解构后可调用 | 原生方法使用原有注册表，克隆共享身份；JS 解构和可写对象属性接口尚不存在 |

以下额外行为由 [`probe-contract-3.0.1.mjs`](probe-contract-3.0.1.mjs) / [`contract-3.0.1.txt`](contract-3.0.1.txt) 在发布 CJS 上复现，不能据此判定 Apex 已实现完整 JS 接口：

| 边界 | 官方实测 | 当前缺口与最小后续工作 |
| --- | --- | --- |
| 直接赋值 `emitter.all = anotherMap` | 暴露的属性改为新地图，方法仍读写创建时捕获的旧地图 | 原生 `all()` 只返回原有地图。JS 适配层需分别保留可写暴露属性和闭包捕获地图；赋值不能偷偷重绑派发注册表 |
| 在 `all` 的数组内 `delete handlers[index]` | 数组长度保留；`slice().map()` 跳过空洞，剩余处理器仍按原顺序运行 | 原生 `Vec<Handler>` 是稠密列表。适配层需保存槽位/空洞身份和长度，并按 JS 删除、追加与 splice 规则处理；不能把稀疏列表静默压缩 |
| 手动 `emit('*', payload)` | 同一 `'*'` 数组执行两遍：先单参数 `payload`，后双参数 `('*', payload)` | 官方源码明示手动触发 `'*'` 不受支持，但运行时仍可观察。原生 `MittTopic::Wildcard` 与 `Event(K)` 独立，回调固定借用键和载荷，不能复现此原始参数列表；若要求这项越过类型约束的兼容，需 JS 动态参数适配层 |

已完整读取发布 `index.d.ts`、三个 dist 文件和三个 sourcemap。类型声明提供逐键 payload 推断、`string | symbol` 键、精确和通配 `on`/`off` 重载、允许 `undefined` 的键的省略 payload 重载，以及可写 `all`。通配 `off('*', handler)` 的声明要求 handler，而运行时也支持省略 handler。类型编译、浏览器 UMD global/AMD 分支、ESM 浏览器装载、IE9 和 gzip 体积尚未验收。三个 dist 的 Node 运行结果一致，不等价于完成浏览器或 TypeScript 验收。

复核命令（Windows，Node `24.18.0`）：

```powershell
node evidence/parity/mitt/probe-3.0.1.mjs target/reference/mitt-3.0.1/package
node evidence/parity/mitt/probe-contract-3.0.1.mjs target/reference/mitt-3.0.1/package
```

第一条命令先校验冻结归档 SHA-256、npm integrity、全部发布文件、版本、三个内嵌源码以及未改动的旧探针和 38 行 fixture，再把原场景分别运行于 CJS、ESM 和 UMD 的 Node 分支。第二条逐行核对新增 19 行边界结果。历史原生验证入口仍为 `cargo test --locked -p apex-app --all-features --test mitt_contract`；本阶段没有执行它。

`Mitt` 是独立原生接口。`AppBus` / `WildcardBus` 仍具有各自的错误隔离和生命周期语义，不能用它们的名称或用例代替上述 mitt 验收。长生命周期回调对注册表的强引用仍可能构成引用环，需由调用方管理生命周期。
