# P0-040 · Button / IconButton 四主题候选（未审核）

游标仍为 `L2/theme/elementPlusLight`。已读 `CREMA-PARITY.md` 附录 B 四主题黄金图规则、`widgets/inputs.rs` 的 `icon_button_view`、`widgets/mod.rs` 的 `ResolvedRecipe`、`paint.rs` 的焦点环、`tests/component_visual.rs` 和 `crates/apex-test/tests/icon_button.rs`。这里是共享视觉门禁，不更新 L1 功能之外的状态，也不作为任何主题的通过凭据。

| 夹具 | 人审总览（不可直接作为基线） | 原图 SHA-256 |
| --- | --- | --- |
| Button | [四主题 × 八态](visual/P0-040/Button-review.png) | [32 张原图](visual/P0-040/Button-candidates.sha256) |
| IconButton | [四主题 × 八态](visual/P0-040/IconButton-review.png) | [32 张原图](visual/P0-040/IconButton-candidates.sha256) |

原图分别在 `target/component-golden-candidates/{button,iconbutton}-88212-1796783584/<fingerprint>/<theme>/<Component>/<state>.png`。指纹见 [fingerprint.txt](visual/P0-040/fingerprint.txt)：Windows 10.0.26300.7760 / x86-64，软件后端，逻辑 96 DPI，无系统字体回退，绑定 Segoe UI（`segoeui.ttf` SHA-256 `8134dbcd09e7b123c9a7f229d49cffbcb01352cc72ea5e1076b65d0dca9f73cd`）。PNG 均为 144×64；四主题各验 default/hover/active/focus/disabled/loading/error/selected。焦点环按现有设计为两色矩形，圆形按钮在环内仍保留真实圆角；另验挂载、鼠标命中、按下、Tab 焦点、主题填充、字形和无变化时不绘制。

```powershell
cargo test --locked --workspace --all-features --test icon_button --test component_visual --no-fail-fast -- --nocapture
$env:APEX_COMPONENT_GOLDEN_FONT = Join-Path $env:WINDIR Fonts/segoeui.ttf
$env:APEX_COMPONENT_GOLDEN = 'candidate'
cargo test --locked --workspace --all-features --test component_visual -- --nocapture
$env:APEX_COMPONENT_GOLDEN = 'check'
cargo test --locked --workspace --all-features --test component_visual -- --nocapture
Remove-Item Env:APEX_COMPONENT_GOLDEN, Env:APEX_COMPONENT_GOLDEN_FONT
```

Windows / Rust 1.96.1：功能测试 1/1，组件 smoke 3/3，候选生成 3/3，64 张各与独立重绘比较 **0/9216** 不同像素（精确 RGB，无掩码）。Button 的 32 张 PNG 与上一轮候选字节一致。只有同指纹、经人工批准的原图才可进入 `tests/goldens/components/`，随后须跑 `check` 验 `diffRatio ≤ 0.005`。本次 `check` 无该基线，退出 101；没有触碰正式图。原始输出 `target/crema-parity/P0-040-icon-{smoke-recheck,candidate,reviewed-check,clippy}.log`。其余组件画廊未验收。
