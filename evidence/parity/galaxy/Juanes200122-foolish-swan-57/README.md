# Galaxy · foolish-swan-57

**已有原生入口；整数物理周期的对照通过。样例未通过。**

独立 ID：`Patterns/Juanes200122_foolish-swan-57.html`，Uiverse.io / Juanes200122，MIT；参考为[冻结台账](../README.md)的 `adbd2adde0a299a3956ea288fb444ec01891ca41`，[原件与捕获摘要](reference.json)。[Apex 入口](../../../../crates/apex-runtime/examples/galaxy_pattern.rs)根据两层硬边对角渐变的叠加结果生成一张 50×50 逻辑像素周期的遮罩，用留存图像四边形从视口左上开始平铺并裁掉超出客户区的部分。遮罩不是浏览器截图；不执行样例 HTML、脚本，也不加载外部资源。装饰图案不提供激活或键盘焦点；离屏空闲不再提交。

2026-12-11，Windows 11 x64 `26300.7760`，RTX 4060 Laptop GPU，Chrome `158.0.8127.108`、Playwright CLI 0.1.25。浏览器的 6 组盒尺寸、默认光标、焦点与输入步骤见 [`chrome-pattern.json`](chrome-pattern.json)。像素比较按 RGB 全图逐像素执行，无掩码。

| 场景 | 观察 |
| --- | --- |
| 软件离屏 196×86 @ 1；212×124、188×48 @ 1.5；113×91、87×18 @ 2 | 五组全图零 RGB 差异，含非整块边缘与视口缩放。 |
| Windows 软件 / DX12 / Vulkan，212×124 → 188×48 @ 1.5 | 六组客户区全图零 RGB 差异。原生悬停为默认箭头；向探针启动的 HWND 投递按下、松开、Tab、Space、Enter，无可见变化。 |
| 软件离屏 212×124 @ 1.25（265×155） | 1,721 像素不同，最大单通道差 219/255。物理周期为 62.5 像素，Apex 最近邻遮罩与浏览器边缘、接缝采样不一致。 |
| Chrome 1.25× pointer-down | 与同视口初始帧相比 3 像素有 1/255 的差异，焦点仍为 `BODY`；未确认差异是否可重复或由点击导致。 |

[`comparison.json`](comparison.json) 保留精确计数、EXE/图像摘要和 `all_compared_rgb_exact: false`。比较器对已知分数周期缺口只输出诊断，不把它从精确验收中排除。

- 1.25×：[Chrome](chrome-212x124-1.25.png) / [按下后](chrome-212x124-1.25-pointer-down.png) / [Apex](apex-212x124-1.25.png)。
- 1.5×：[Chrome](chrome-212x124-1.5.png) / [软件](windows-software-212x124-1.5.png) / [DX12](windows-dx12-212x124-1.5.png) / [Vulkan](windows-vulkan-212x124-1.5.png)。

待办：复测浏览器分数周期与像素稳定性、实现等价分层采样、复测原生分数缩放及 Linux/macOS、验收原生辅助功能桥接。此阶段不是帧率或性能证明。

### 复跑

`$zip`、`$cli` 见[总台账](../README.md)。使用不存在的输出目录；`--windows` 捕获需要空闲前台桌面与 150% 缩放，可省略以仅跑离屏。

```powershell
$dir = 'target/reference/galaxy-foolish-swan-rerun'
python -B scripts/audit-galaxy.py $zip --capture-pattern 'Patterns/Juanes200122_foolish-swan-57.html' --output $dir --playwright-cli $cli
cargo build --locked -p apex-runtime --example galaxy_pattern
$exe = './target/debug/examples/galaxy_pattern.exe'
& $exe --sample foolish-swan-57 --capture $dir
python -B scripts/check-galaxy-pattern.py $dir --windows $exe
cargo test --locked -p apex-runtime --all-features --lib --example galaxy --example galaxy_pattern
```
