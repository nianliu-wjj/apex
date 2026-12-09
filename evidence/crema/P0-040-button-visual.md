# P0-040 · 四主题 Button 候选图（待人工审查）

当前游标仍为 `L2/theme/elementPlusLight`。此阶段只建立共享的组件像素检查与 Button 样例，不是四主题或 Button 视觉验收回执。已读：附录 A §2.3、附录 B §3.2 / §6.3、Apex `widgets/inputs.rs::button_view`、`apex-test/src/golden.rs`、`HeadlessWindow` 与工作台黄金图测试。工作台截图未修改，也未用 Crema 图作 Apex 证据。

- [`tests/component_visual.rs`](../../tests/component_visual.rs) 挂载真实 `button_view`，通过指针移动/按下产生 hover/active，使用焦点遍历产生 focus，使用 `BaseState` 产生 disabled/loading/error/selected；断言真实字形、填充、焦点像素与无待绘制的空闲帧。默认测试使用仓库既有的 Ahem 字形夹具；候选和正式检查必须指定真实字体。
- 当前 Windows 10.0.26300.7760 / x86_64 / `apex-software`；144×64 像素，离屏 scale 1（96 DPI，不是桌面 DPI）。字体固定为 `sans-serif → Segoe UI`，禁用系统字体枚举；`segoeui.ttf` SHA-256 `8134dbcd09e7b123c9a7f229d49cffbcb01352cc72ea5e1076b65d0dca9f73cd`。实际指纹：`windows-microsoft-windows--version-10.0.26300.7760--x86-64-96dpi-segoe-ui-b61ea17d31304bbe-apex-software`。
- [人工审查总览](../../target/component-golden-candidates/button-85992-1796781611/Button-review.png) · [32 张 PNG 的 SHA-256 清单](../../target/component-golden-candidates/button-85992-1796781611/Button-candidates.sha256)。原图在该次运行的 `<指纹>/<主题>/Button/<状态>.png`，四主题各八种状态。每张候选图与独立新渲染对照均为 **0/9216** 不同 RGB 像素，且同主题各状态不重复。这个结果只验证确定性，还未和已审查基线比较。
- 正式阈值：`apex_test::compare_golden`，任一 RGB 通道变化都计该像素不同（容差 0、掩码无），每张 `diffRatio ≤ 0.005`（9216 像素最多 46 个不同）。阈值单测确认 1/200 可通过、2/200 和不完整比较不可通过。`candidate` 只新建 `target/component-golden-candidates/` 下的目录，不写正式路径；`check` 只读 `tests/goldens/components/<指纹>/`，要求清单精确匹配、每张 PNG 存在且尺寸正确。显式检查找不到同指纹基线会报缺失，不拿其他机器的图强比。

```powershell
cargo test --locked --test component_visual -- --nocapture
$env:APEX_COMPONENT_GOLDEN_FONT = Join-Path $env:WINDIR Fonts/segoeui.ttf
$env:APEX_COMPONENT_GOLDEN = 'candidate'
cargo test --locked --test component_visual -- --nocapture
$env:APEX_COMPONENT_GOLDEN = 'check'
cargo test --locked --test component_visual -- --nocapture
Remove-Item Env:APEX_COMPONENT_GOLDEN, Env:APEX_COMPONENT_GOLDEN_FONT
```

结果（Rust 1.96.1）：默认测试 2/2，候选生成 2/2，显式 `check` 因没有经人工审查的同指纹基线退出 101，未把缺失当通过；工作区 fmt、工作台全部 target / feature Clippy 通过。原始日志：`target/crema-parity/P0-040-button-{smoke-final,candidate-final,reviewed-check-final,fmt,clippy}.log`。只在 `target/` 保留候选与日志；复现命令可新建一组，不覆盖旧图。待审查时需确认焦点环、各状态、配色、字形和剪裁，再把获准的**原图和同指纹清单**纳入正式路径并重跑 `check`。
