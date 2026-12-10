# mitt · 同步派发实测

**状态：下表原生运行时用例通过；不声称 TypeScript API 或浏览器分发兼容。**

Atlas §48 的参考是 [developit/mitt](https://github.com/developit/mitt/tree/6b41670516ed8e8b738612f60491995470aa63b3)（MIT），`3.0.1-1-g6b41670`，不是 `3.0.1` 标签。冻结 [源码 ZIP](https://codeload.github.com/developit/mitt/zip/6b41670516ed8e8b738612f60491995470aa63b3) 的 SHA-256 为 `306bc684fafb991ceff63212e352589e22f890a9d4e357a352c4d4bcfe0ff374`。`src/index.ts` 的 SHA-256 为 `1536a2dd71d64785d811076beee6d970583ca555dd34ce839face641a200054b`；参考类型用例 `test/test-types-compilation.ts` 的 SHA-256 为 `ea625d6ba9a8bd1b44ab24715bd84745db2a38efec69d3441c1774bd89c67bc8`。

| 冻结参考的运行时行为 | Apex 实现与差分覆盖 |
| --- | --- |
| 工厂可接收预置 `Map`，保留地图和数组身份 | `Mitt::with_registry`、克隆和 `all` 共享有序注册表；验证注入、枚举顺序、直接追加和 `clear` |
| 精确键区分大小写；原型名和不同 symbol 不冲突 | `MittTopic::Event(K)` 使用调用方定义的键相等性；验证 `Ready`/`ready`、`constructor`、同显示名的两个不同键 |
| `on` 允许重复；`off` 只移除首个同一回调；按键清空不删键 | `Rc` 句柄身份；验证精确和通配重复、未注册回调/键的无操作、旧列表不被清空以及新列表仍在原位置 |
| 同步运行精确阶段，再取得通配列表；每个阶段单独快照 | 验证精确回调增删后立即重入、外部当前快照保留、精确阶段可改变通配列表、通配阶段增删只影响下一次派发 |
| 省略载荷、对象身份不变、抛错即中止并由调用方接收 | 用 `Option` 承载省略值；验证共享载荷地址和修改、两阶段分别中止以及同一个错误对象返回 |

在 Windows 使用 Node 24.18.0 直接运行冻结 TS 源码。先校验 ZIP SHA-256 并解压，将准确的 `src/index.ts` 路径传入；探针会再次核验源文件摘要。其输出与 [`dispatch.txt`](dispatch.txt) 逐行相同（38 行）；Rust 用同一份文件作为期望结果：

```powershell
node evidence/parity/mitt/probe.mjs <解压后的-src/index.ts>
cargo test --locked -p apex-app --all-features --test mitt_contract
```

`Mitt` 是独立的原生接口；`AppBus` / `WildcardBus` 仍保留各自原有的错误隔离和生命周期。原生 `Mitt` 的回调借用键和载荷，精确回调可忽略键；返回 `Err` 对应中止，panic 不拦截。不提供上游 TypeScript 的逐键载荷推断、JS 解构调用或 ES/CJS/UMD 包，未实测 IE9 和 gzip 体积；“*”用独立、不可作为事件键派发的 `Wildcard` 变体表示，不支持绕开 TS 约束后直接 `emit('*')` 的行为。长生命周期回调不要强引用自己的注册表。
