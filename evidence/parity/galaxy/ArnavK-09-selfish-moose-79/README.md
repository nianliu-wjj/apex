# Galaxy · selfish-moose-79

**Windows 样例验收通过；Linux/macOS 原生未验收。**

- 独立验收 ID：`Patterns/ArnavK-09_selfish-moose-79.html`，Uiverse.io / ArnavK-09，MIT。参考为[冻结台账](../README.md)的 `adbd2adde0a299a3956ea288fb444ec01891ca41`；原件、夹具、浏览器产物的 SHA-256 见 [`reference.json`](reference.json)。参考夹具仅添加一个固定覆盖视口的父容器，为原始 `width/height: 100%` 提供明确尺寸；未改动原件，不执行样例脚本、不加载外部资源。
- [原生入口](../../../../crates/apex-runtime/examples/galaxy_pattern.rs)按物理行计算 CSS 30px 重复周期、底部 1px 黑色硬停点及分数缩放的接缝采样；绘制使用 Apex 的留存四边形，不使用浏览器、快照贴图或源 HTML。缩放/调整大小后弃用旧几何；静止时未产生后续离屏帧。装饰不暴露可聚焦或可激活的子控件。
- 2026-12-11，Windows 11 x64 25H2 `26300.7760`、RTX 4060 Laptop GPU；Rust 1.96.1、Python 3.14.6、Pillow 12.3.0、Chrome `158.0.8127.108`、Playwright CLI 0.1.25。浏览器未滚动；缩放后图案仍从上沿开始平铺；点击、Tab、Space、Enter 不改变焦点（`BODY`）或像素，[原始记录](chrome-pattern.json)。

| 证据 | 视口与物理尺寸 | 结果 |
| --- | --- | --- |
| 软件离屏 | 196×86 @ 1；212×124 @ 1.25、1.5；188×48 @ 1.5；113×91、87×18 @ 2 | 六组全图 **0 个 RGB 像素不同**。包含不满一个周期、分数滤波和上下调尺寸。 |
| Windows 软件、DX12、Vulkan | 212×124 → 188×48 @ 1.5（318×186 → 282×72） | 三个后端，两个尺寸，全部 **0 个 RGB 像素不同**。真实悬停为默认箭头；向同一前台 HWND 投递按下/松开、Tab、Space、Enter，无可见变化。 |

[对照结果和原生 EXE 摘要](comparison.json)；[浏览器 1.5×](chrome-212x124-1.5.png) / [Apex 软件](windows-software-212x124-1.5.png) / [Apex DX12](windows-dx12-212x124-1.5.png) / [Apex Vulkan](windows-vulkan-212x124-1.5.png)。Windows 探针只对自己启动的 HWND 临时关闭 DWM 的外框圆角与边框颜色，等待新尺寸稳定，再抓整个客户区，不裁掉内容或放宽比较阈值。没有测 OS 辅助功能桥接、其他桌面平台或物理刷新；此结果不计为 Galaxy 跨平台全量完成或性能门禁通过。

从仓库根目录复跑（`$zip` 与 `$cli` 见[总台账](../README.md)；`--windows` 需要空闲前台桌面与 150% DPI，可省略以只复跑离屏）：

```powershell
$dir = 'target/reference/galaxy-selfish-moose-rerun'
python -B scripts/audit-galaxy.py $zip --capture-pattern 'Patterns/ArnavK-09_selfish-moose-79.html' --output $dir --playwright-cli $cli
cargo build --locked -p apex-runtime --example galaxy_pattern
$exe = '.\target\debug\examples\galaxy_pattern.exe'
& $exe --capture $dir
python -B scripts/check-galaxy-pattern.py $dir --windows $exe
cargo test --locked -p apex-runtime --all-features --lib --example galaxy --example galaxy_pattern
```
