# Galaxy · foolish-swan-57

**125% 缩放的像素差异已收敛；样例仍未通过完整验收。**

独立 ID：`Patterns/Juanes200122_foolish-swan-57.html`，Uiverse.io / Juanes200122，MIT。参考为[冻结台账](../README.md)的 `adbd2adde0a299a3956ea288fb444ec01891ca41`。[Apex 入口](../../../../crates/apex-runtime/examples/galaxy_pattern.rs)分别过滤两层 50×50 逻辑像素周期的硬边渐变，在白底上按 sRGB 合成，再用留存图像四边形从视口左上平铺并裁到客户区。图案直接生成，不使用浏览器截图，不执行样例 HTML 或脚本，也不加载外部资源。装饰图案不提供激活或键盘焦点；离屏空闲不再提交帧。

2026-12-11，Windows 11 x64 `26300.7760`，Chrome `158.0.8127.108`、Playwright CLI 0.1.25。像素比较覆盖全图 RGB，无掩码。

| 场景 | 复测结果 |
| --- | --- |
| 软件离屏 196×86 @ 1；212×124、188×48 @ 1.5；113×91、87×18 @ 2 | 五组全图零 RGB 差异，含非整块边缘与视口缩放。 |
| 软件离屏 212×124 @ 1.25（265×155） | 物理周期为 62.5 像素；不同像素从最近邻实现的 1,721 降至 195，最大单通道差从 219/255 降至 1/255。 |
| Windows 软件 / DX12 / Vulkan，212×124 → 188×48 @ 1.5 | 三后端、两种客户区尺寸全图零 RGB 差异。新构建未取得探针要求的前台焦点，截图复测未包含原生光标与键鼠。 |
| Chrome 六组视口 | 重抓的基准图与原捕获字节一致；hover、pointer-down、click、Tab、Space、Enter 均未改变画面，焦点始终为 `BODY`。没有重现旧捕获在 1.25× pointer-down 时出现的 3 像素微差。 |

[本轮比较结果](srgb-fractional/comparison.json)记录了 EXE 与图像摘要，以及 `all_compared_rgb_exact: false`。已知残差上限只用于诊断，任何非零差异仍不计为通过。[重抓清单](srgb-fractional/reference.json)和[浏览器输入记录](srgb-fractional/chrome-pattern.json)随本轮结果保存。六张 Chrome 基准图、六张 Windows 客户区图都和本目录原图逐字节相同，不重复保存。 补充回归测试后的最终构建离屏结果一致，但桌面探针未取得未遮挡的客户区；原生截图以记录中的 EXE 摘要为准。

- 1.25×：[Chrome](chrome-212x124-1.25.png) / [旧 Apex](apex-212x124-1.25.png) / [本轮 Apex](srgb-fractional/apex-212x124-1.25.png)。
- 1.5×：[Chrome](chrome-212x124-1.5.png) / [软件](windows-software-212x124-1.5.png) / [DX12](windows-dx12-212x124-1.5.png) / [Vulkan](windows-vulkan-212x124-1.5.png)。

[旧版比较结果](comparison.json)保留 `2cd1656` 最近邻实现的前台输入证据：默认箭头，按下、松开、Tab、Space、Enter 均无可见变化。[旧浏览器探针记录](chrome-pattern.json)与 [1.25× 按下帧](chrome-212x124-1.25-pointer-down.png)仅作历史对照。

待办：消除剩余分数周期像素差异，复测 Windows 125% 原生窗口和前台输入，验收 Linux/macOS、原生辅助功能桥接。此阶段不是帧率或性能证明。

### 复跑

`$zip`、`$cli` 见[总台账](../README.md)。使用不存在的输出目录。Windows 捕获需要 150% 缩放和未遮挡的客户区；移除 `--pixels-only` 可补测原生光标和键鼠（要求探针窗口取得前台焦点）。若只跑离屏，省略 `--windows $exe --pixels-only`。

```powershell
$dir = 'target/reference/galaxy-foolish-swan-rerun'
python -B scripts/audit-galaxy.py $zip --capture-pattern 'Patterns/Juanes200122_foolish-swan-57.html' --output $dir --playwright-cli $cli
cargo build --locked -p apex-runtime --example galaxy_pattern
$exe = './target/debug/examples/galaxy_pattern.exe'
& $exe --sample foolish-swan-57 --capture $dir
python -B scripts/check-galaxy-pattern.py $dir --windows $exe --pixels-only
cargo test --locked -p apex-runtime --all-features --lib --example galaxy --example galaxy_pattern
```
