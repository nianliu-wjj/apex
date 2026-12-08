# P0-013 · Panel · 功能

ID: L1/Panel/function

实现: `crates/apex-components/src/widgets/layout.rs:62,77,101`（公开 `PanelModel` / `panel_view`，复用 Card 表面与现有折叠控制，不新增渲染组件）；`crates/apex-components/src/widgets/inputs.rs:1488`（折叠/展开保留命名按钮，关闭时卸载任意 Element 内容）；`crates/apex-runtime/src/accessibility.rs:278`（展开状态的语义桥）。

已读：`D:/Crema/docs/crema/CREMA-PARITY.md:114,335,553`（标题、折叠、内容，作为组合配方）、组件 CSV `Panel` 行、`SESSION-CONTEXT.md:296`；Apex 的 Card/Collapsible/Accordion、`Event`、Element、AccessKit 投影、Harness/SceneQuery 和 widget 集成测试。Card 样式与原调用签名不变。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，在 Apex 根目录：

```powershell
cargo fmt --all --check
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --lib --test accessibility --test panel --all-features --no-fail-fast
cargo test --locked -j 2 -p apex-components --test widgets --all-features
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令，日志 `target/crema-parity/P0-013-{fmt,targeted,widgets,clippy}-windows.log`。

结果: 89 项通过、0 失败；格式与严格 Clippy 通过。包括旧 Card / Collapsible / Accordion 的组件集成回归。

| 测试 | 可复核行为 |
| --- | --- |
| `panel_disclosure_requests_visibility_without_owning_body_state` (`crates/apex-test/tests/panel.rs:14`) | 静态标题为 Heading；真实点按请求开闭但不抢占父组件状态；折叠卸载表单，重开保留已编辑的父组件值；按钮身份不变。 |
| `panel_accesskit_reports_named_disclosure_and_removes_collapsed_content` (`crates/apex-runtime/tests/accessibility.rs:1231`) | 投影控制为命名 Button，标记不进入名称；开/闭状态与内容一致；通过 AccessKit Click 操作，拒绝已卸载控件的旧动作。 |

只回写功能格。折叠体内需要保留的业务状态放在父组件；未宣称四主题黄金图、逐键矩阵或原生 UIA 已验收。
