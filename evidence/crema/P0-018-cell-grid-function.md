# P0-018 · CellGrid · 功能

ID: L1/CellGrid/function

实现: `crates/apex-components/src/widgets/cell_grid.rs:8,17,27,34,60`（稀疏字符模型、写入校验、独立的等宽裁剪视图）；`crates/apex-components/src/widgets/mod.rs:6`（公共 API）。视图复用 Apex 双轴虚拟化，不挂载全量单元格，使用语义 Canvas/Text 和具名 Grid。终端内部 PTY cell 模型不作为本项证据。

已读：组件 CSV `CellGrid` 行；`D:/Crema/docs/crema/CREMA-PARITY.md:121,515,561,703`、`SESSION-CONTEXT.md:294–298`、只读 `parity/conformance.md:107–108`；Apex `docs/apex/APEX.md:7058–7110,7852`、`docs/apex/IMPLEMENTATION.md:139`；`apex-terminal` 的 cell/grid、`apex-components` 的虚拟网格和绘制路径、`apex-runtime` AccessKit、`apex-test` Harness。附录表包含 L1 单项，早期 §4 却称不新增通用组件；按本次协议提供独立模型和视图，分母不变。

复现: 2026-12-09，Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，从 Apex 仓库根目录执行：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo fmt --all --check
cargo test --locked -j 2 -p apex-test -p apex-runtime --all-features --test cell_grid --test virtual_grid --no-fail-fast
cargo clippy --locked -j 2 -p apex-test -p apex-runtime --all-features --test cell_grid --test virtual_grid -- -D warnings
```

结果: 6 通过（4 项 CellGrid 特有、2 项虚拟网格回归），0 失败、0 跳过；格式和严格 Clippy 通过。日志：`target/crema-parity/P0-018-{cell-grid-recheck,clippy-recheck}-windows.log`。

| 用例 | 实测断言 |
| --- | --- |
| `cell_grid_rejects_invalid_writes_and_preserves_snapshots`（`crates/apex-test/tests/cell_grid.rs:11`） | 100 万 × 100 万稀疏网格维数和末格、未写格为空格、越界/断行字符和非法尺寸、空格清除、宽字符标量的读写、旧快照不变。 |
| `cell_grid_clips_ink_to_one_cell_and_updates_without_moving_neighbors`（同文件 `:41`） | 软件渲染 1.5×，RTL 外层仍保持网格坐标；写入后确有非零像素变化且仅在对应 9×30 px 单元，邻格节点与几何不变；清除后逐像素等于原帧；手动时钟推进空闲零新增帧。 |
| `cell_grid_mounts_offscreen_values_on_demand_and_handles_empty_grids`（同文件 `:116`） | Headless 滚轮揭示初始未挂载的第 30 行，显示其字符、几何正确、挂载总节点少于 180；空网格无伪造单元格。 |
| `cell_grid_exposes_named_grid_rows_and_cell_content`（`crates/apex-runtime/tests/virtual_grid.rs:149`） | 实际 AccessKit 更新：Grid 名称、行列数、Row/Cell 坐标索引、非空格的 Label 值。 |

仅验收单标量固定单元格功能。共享快照后的写入可复制已填充单元，不声称密集数据写入恒定成本；不提供终端双宽规则、多标量字形整形或编辑器。软渲染像素隔离断言不是人工批准的四主题黄金图；未回写其它四维、L3 或 L4。
