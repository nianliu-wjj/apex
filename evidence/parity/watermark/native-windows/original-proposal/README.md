# Apex 原生文本水印对照候选

此目录仅准备候选，未应用生产、未编译、未启动原生窗口或浏览器。参考来自已提交的 `evidence/parity/watermark/browser-reference-windows`：实际 Naive UI 2.45.3 `NWatermark`、Vue 3.5.34、真实 Edge Canvas/CSS。原正式证据保持不变。

`native-example.patch` 仅新增 `crates/apex-runtime/examples/watermark.rs`，无需修改 Cargo 或增加依赖。样例使用已有 `watermark_view` 和 `WatermarkSpec`，不导入参考图片。底层白色按钮显式设置 padding/radius 为 0，并使用已有的键盘可见焦点环，避免默认圆角、内边距和指针焦点描边干扰对照。点击后背景改为 RGB(235,245,255)，与冻结官方浏览器 harness 相同。

六案例与原 `cases.json` 对齐：

| 案例 | 文本 | 角度 / alpha | tile / gap / offset（逻辑像素） |
| --- | --- | --- | --- |
| default | A | 0 / .3 | 32×32 / 0×0 / 0×0 |
| rotated | CONFIDENTIAL、空行、A | -22 / .12 | 180×80 / 20×16 / 24×28 |
| fractional | A | -22 / .3 | 32.1×33.2 / 2.2×3.4 / 3×8 |
| gap-ink | AAAA | 0 / .3 | 32×32 / 16×16 / 28×10 |
| empty | 空字符串 | 0 / .3 | 32×32 / 0×0 / 0×0 |
| alpha0 | A | -22 / 0 | 32×32 / 0×0 / 0×0 |

均请求 Arial、fontSize 14、独立 lineHeight 14、weight 400 和 RGB(128,128,128)。旧浏览器参考保留六案例 × 五档 deviceScale（1/1.25/1.5/1.75/2）；本候选只采集本机实际 DPI 144 的 scale 1.5，GPU/software 共 12 次独立进程。其余四档是浏览器参考，不构造假原生 DPI。

`check-watermark-windows.py` 仅启动调用者提供的已构建 EXE。要求原生 `GetDpiForWindow=144`、样例实际 `window.scale_factor=1.5`、client=480×288、Ui 两层 bounds=[0,0,320,192] 同时成立。WindowOptions 请求逻辑 320×192；如实际结果不同，记录失败，不 resize 使其通过。脚本将自己的坐标线程设为 per-monitor DPI context 并在结束时恢复。

采集通过精确 PID/title 找到自己启动的 HWND，移动此窗口至 (64,64) 并设为 topmost，申请关闭圆角。截图前后检查四角和中心的 `WindowFromPoint`，保留拒绝次数；这五点检查不是逐像素遮挡图。每阶段需两次相同物理 client 截图，稳定与参考相等独立判断，真实不相等仍立即保存。初始完整 client RGB 与既有真实浏览器 frame PNG 全像素精确比较；没有 epsilon、阈值、重新采样、位移校准或颜色归一化。Pillow/Windows/Python 版本、EXE 前后身份、源码前后身份都会记录。

样例在真正 `inspect_presented_view` 回调导出原生 ImageQuad 的不可变 `Bitmap::bytes()`，记录全部 source/destination/clip/tint、真实 atlas extent、scale、角色与 frames。只用 Bitmap 的分配身份去重导出，像素比较不使用身份相等。导出 `.rgba` 为实际整图集，不是重建的参考。collector 先在真实浏览器 cell 尺寸上验证整 atlas 每个字节的完整周期，再裁出第一 cell；这个裁切不伪称读取了组件的私有 cell 尺寸。整 atlas、裁切 raw、PNG、alpha 直方图、非零 RGB、进入 nominal tile 右侧 gap 的墨迹数量均保留。

tile 比较分别记录：Apex 原始 straight-alpha RGBA 对真实浏览器 `getImageData` RGBA，以及对 Pillow 独立解码的原始官方 PNG。浏览器 PNG 与 `getImageData` 也独立比较。Naive 参考低 alpha 灰色像素已有不同 RGB 值；Apex 使用自己的 Parley/Swash 字形图集与四点旋转覆盖，不因这类差异预先认定字体或实现缺陷，不改像素使其相等。alpha0/empty 在 Apex 实际没有 bitmap，会记录真实 absence 与浏览器原始 RGBA 全零，不生成“原生透明 tile”。

原 Naive 设置 CSS `background-size: authored_width px auto`，高度由实际整数 Canvas aspect 决定。Apex 当前 tile/gap、atlas logical extent 为 f32；浏览器 authored 参数为 JS double。collector 记录真实第一 ImageQuad extent 除以已验证重复次数与浏览器 width/auto-height 的精确数值差异，数值比较与最终画面比较分别报告。gap 是 Canvas 的绘制面积，允许长文本和旋转墨迹进入，不要求 gap 恒透明。

通过真实 HWND 排队 WM_MOUSEMOVE/WM_LBUTTONDOWN/WM_LBUTTONUP 激活底层按钮，要求实际 presented 元数据 clicks 0→1，并保存激活后截图。这证明原生消息处理与水印叶透传，不是物理鼠标输入。浏览器原证据仅 alpha0 做过底层 click；本候选六例都运行此功能检查。empty/alpha0 激活后完整 RGB 对照为从被冻结浏览器按钮 style 得到的均匀蓝色背景，明确标作 harness-derived，不标作浏览器截图。

字体环境将记录 Windows Arial registry/文件字节，并与原浏览器阶段安装文件比较。原 CDP DOM 探针是 Arial/ArialMT，不能证明 Canvas 最终字体文件；Apex 既有公开 Ui API 也不暴露当前 GlyphAtlas 选中的字体文件。两端都请求 Arial，实际同文件匹配仍未独立证明；不新增通用字体 inspection API。

以下命令供父任务审阅、串行应用后执行，此阶段未执行 Cargo 或 native：

```powershell
git apply --check target/reference/watermark-apex-native-proposed/native-example.patch
git apply target/reference/watermark-apex-native-proposed/native-example.patch
cargo fmt --all -- --check
cargo test -p apex-runtime --all-targets --all-features
cargo clippy -p apex-runtime --all-targets --all-features -- -D warnings
cargo build -p apex-runtime --example watermark --release
python target/reference/watermark-apex-native-proposed/check-watermark-windows.py target/release/examples/watermark.exe target/reference/watermark-apex-native-checks/round001
python target/reference/watermark-apex-native-proposed/verify-watermark-native.py --capture target/reference/watermark-apex-native-checks/round001 --manifest-sha256 <实际冻结manifest SHA256>
```

需由父任务将实际 build 原始日志、exit、稳定源码和 EXE 来源一起冻结；仅 EXE hash 不证明由当前源码构建。collector 不运行 Cargo、npm、浏览器或上游构建脚本，只发送关闭消息给自己启动的 HWND；超时仅终止自己的 Popen 进程。所有失败、原始 stdout/stderr、PNG/RGBA 和 manifest 保留。原生比较失败返回 1，不覆盖旧 round。

`verify-watermark-native.py` 默认只读：验证现有 30 浏览器参考和 comparator 单字节、alpha、末尾周期篡改等六条自检，返回的 `native_validation_completed=false` 表示没有原生验收。指定既有 capture 时逐项检查 exact membership/SHA、原 stdout 中的 PID/角色/scale/frame 声明与保存 pixels，重算独立 tile/full frame；不写文件，不启动进程，不重采，不用后续源码覆盖历史 before/after snapshot。

当前仍缺实际 Windows GPU/software 六案例 native 运行、独立同字体文件证明、真实其他四档 native DPI、全部 Watermark image/cross/fullscreen/CSS-font 能力，以及 FPS/物理刷新率/跨平台/全部 UI 框架验收。候选和静态 reference 核验不表示这些目标完成。
