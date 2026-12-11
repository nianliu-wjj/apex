# Galaxy · tender-cougar-31

**已有原生候选；Windows 精确像素验收尚未通过，Linux/macOS 未验收。**

- 独立验收 ID：`Patterns/16alves02_tender-cougar-31.html`，Uiverse.io / 16alves02，MIT；[冻结参考和产物哈希](reference.json)。夹具仅给原始 `width/height: 100%` 一个确定的视口尺寸，未改动原件或执行原件脚本。
- [Apex 原生入口](../../../../crates/apex-runtime/examples/galaxy_pattern.rs)按逻辑宽度 120 px 从左沿横向平铺三种颜色：x=36 px、84 px 为硬停点。窗口大小和缩放变化后重算留存四边形；不嵌网页，未缓存截图。两个图案的离屏用例验证了换尺寸后的像素与零空闲帧。
- 2026-12-11，Windows 11 x64 25H2 `26300.7760`，RTX 4060 Laptop GPU，Rust 1.96.1、Python 3.14.6 / Pillow 12.3.0、Chrome `158.0.8127.108` / Playwright CLI 0.1.25。每组用完整 RGB 图像比较，不裁像素。

| 证据 | 结果 |
| --- | --- |
| 196×86 @ 1；212×124 @ 1.25 和 1.5；188×48 @ 1.5；113×91、87×18 @ 2 离屏 | 六组与参考的最大单通道差异均为 1/255；不同像素依次为 462、1,174、1,695、567、1,219、164。 |
| 原生 Windows 软件、DX12、Vulkan，212×124 → 188×48 @ 1.5 | 三后端 RGB 与各自尺寸的 Apex 软件离屏结果逐字节一致；与 Chrome 分别有 1,695 和 567 个像素不同。 |
| 两种尺寸下的 Windows 原生图案 / 浏览器键鼠 | 原生在缩小后的窗口中为默认箭头，悬停、按下、松开及 Tab、Space、Enter（各键按下/松开）均未改变任何客户端像素。Chrome 六组共 36 步保持 `BODY` 焦点；其中 87×18 @ 2 的点击后截图与同页基线有 143 个像素不同，最大单通道差 1/255。 |

[比较记录](comparison.json)的量化差异界限**只用于诊断**；`all_compared_rgb_exact` 为 `false`。原始色块没有 Chrome 截图中的单级色值分布，部分色值在浏览器重复捕获中也发生变化；这不是像素通过，尚未确认浏览器参考渲染的波动来源。[浏览器基线](chrome-87x18-2.png) · [同页点击后](chrome-87x18-2-click.png) · [浏览器 1.5×](chrome-212x124-1.5.png) · [Windows 软件](windows-software-212x124-1.5.png) · [DX12](windows-dx12-212x124-1.5.png) · [Vulkan](windows-vulkan-212x124-1.5.png)。同版本 [selfish-moose-79](../ArnavK-09-selfish-moose-79/README.md) 复测在软件离屏和三个 Windows 原生后端仍为 RGB 零差异；该样例未放宽比较。未测原生辅助功能桥接。

复跑（`$zip`、`$cli` 见[总台账](../README.md)，每次使用新目录；省略 `--windows` 只测离屏）：

```powershell
$dir = 'target/reference/galaxy-tender-cougar-rerun'
python -B scripts/audit-galaxy.py $zip --capture-pattern 'Patterns/16alves02_tender-cougar-31.html' --output $dir --playwright-cli $cli
cargo build --locked -p apex-runtime --example galaxy_pattern
$exe = '.\target\debug\examples\galaxy_pattern.exe'
& $exe --sample tender-cougar-31 --capture $dir
python -B scripts/check-galaxy-pattern.py $dir --windows $exe
cargo test --locked -p apex-runtime --all-features --lib --example galaxy --example galaxy_pattern
```
