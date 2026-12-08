# P0-005 · Log · 功能

ID: L1/Log/function

实现: `crates/apex-components/src/log.rs:72`（`Log`、批量追加 `:110`、级别过滤 `:164`、自动跟随 `:183`、视图 `:200`）；`crates/apex-components/src/virtual_list.rs:421` 消费一次性的跟随请求。保留上限作用于过滤前的输入；显示行仅挂载视口及少量预留行。变化发布为 append/clear/filter。滚动视口可聚焦，独立的 Alert 节点更新最后一条新增错误。

Windows 11 x86_64 build 26300，Rust 1.96.1，Apex 根目录：

```powershell
cargo test --locked -j 2 -p apex-runtime -p apex-test --all-features --lib --test accessibility --test log log_
cargo test --locked -j 2 -p apex-components -p apex-runtime -p apex-test --all-features --lib --test accessibility --test section_list --test log
cargo fmt --all --check
cargo clippy --locked -j 2 --workspace --all-targets --all-features -- -D warnings
```

复现: 运行以上命令。运行日志在 `target/crema-parity/P0-005-{targeted,regression,clippy}-windows.log`。

结果: 5 项定向测试通过。相关回归共 78 项（30 组件单元 + 33 运行时单元 + 9 AccessKit + 3 Log + 3 SectionList），0 失败。格式与全工作区 Clippy 通过。

| 测试 | 可复核行为 |
| --- | --- |
| `log_batches_high_frequency_appends_with_bounded_retention_and_mounted_rows` | 一批追加 100,000 行只发一次事件；保留最新 32,000 行，实际挂载少于 32 个节点；滚动后可查最早保留行；验证筛选为空、清空和各事件 |
| `log_follows_only_matching_appends_when_enabled` | 退回首行后，过滤掉的新记录不抢滚动；显示的新记录跟随；暂停时保留视角，恢复后到尾端 |
| `log_zero_capacity_and_invalid_row_height_are_safe` | 不保留记录、不发出事件；无效行高返回错误 |
| `log_viewport_tab_and_home_end_page_keys_scroll_the_mounted_rows` | Tab 顺序、PageUp/PageDown/Home/End 和实际虚拟行滚动 |
| `log_accesskit_scroll_and_live_errors_keep_a_stable_announcement_node` | ScrollView 支持键盘与辅助技术滚动；稳定的原子 assertive Alert，连发取最新、重复错误仍更新、改过滤不重播、清空撤去文本 |

只回写功能格；不将功能样本折算为四主题黄金图或完整交互、键盘、a11y 维度。
