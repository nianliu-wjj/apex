# P0-014 · Thing · 功能

ID: L1/Thing/function

实现: `crates/apex-components/src/widgets/display.rs:262,270,304`（公开 `widgets::Thing`，按语义组合标题、可选描述、前缀与任意内容，逻辑方向缩进）；`:232,335`（与 `list_item` 共用容器配方，不改变原 API）。

已读：组件 CSV `Thing` 行、`D:/Crema/docs/crema/CREMA-PARITY.md:115,336,554`（信息行与键值组合），`SESSION-CONTEXT.md:296`，只读参照 `parity/naive-ui.md:81`；Apex 的 `list_item`、`key_value`、Element 布局和角色、AccessKit 投影、Harness 与 widget 集成测试。

2026-12-09，Windows 11 x64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo fmt --all --check
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --lib --test catalog_extras --test accessibility --test thing --test panel --test widgets --all-features --no-fail-fast
cargo test --locked -j 2 -p apex-components --doc --all-features
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令，日志 `target/crema-parity/P0-014-{fmt,targeted,doc,clippy}-windows.log`。

结果: 93 项相关测试、12 项文档测试通过，0 失败；格式与严格 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `thing_places_heading_description_and_key_value_in_both_indent_modes` (`crates/apex-test/tests/thing.rs:13`) | Headless/Harness 检查缩进与通栏分别在 LTR、RTL 的对齐，保留 Heading，内容布局正确；标题不承接按钮动作，嵌套按钮实际可点击。 |
| `thing_accesskit_keeps_reading_order_and_only_nested_controls_in_tab_order` (`crates/apex-runtime/tests/accessibility.rs:1280`) | 遍历 AccessKit 父子关系验证标题、描述、键值正文和按钮的顺序，空白描述和装饰前缀省略；Heading 不拦截 Tab，嵌套动作保持独立。 |
| `widgets::display::Thing`（文档示例） | 公共 API 可把 `key_value` 直接组合到内容槽。 |

只回写功能格；布局断言不算四主题黄金图，AccessKit 树不等于已做原生 UIA 验收。
