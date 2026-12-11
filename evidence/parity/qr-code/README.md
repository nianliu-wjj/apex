# QRCode 标准矩阵与原生图像子集

本阶段删除 Apex 的重复载荷位伪矩阵与 `QR NxN` 文字视图，使用官方 `qrcodegen = "=1.8.0"` 编码完整 QR 符号，通过单张 `Bitmap` / `ImageQuad` 绘制。此阶段不宣称 Naive UI `NQrCode` 全组件功能覆盖。

## 固定参考身份

基线日期为 **2026-12-11**。官方 crates.io 元数据的最新稳定版本为 **1.8.0**，发布于 **2022-04-17T04:30:08.593991Z**，未撤回。官方 `v1.8.0` Git 提交为 `720f62bddb7226106071d4728c292cb1df519ceb`；crate 的 `.cargo_vcs_info.json` 与该提交相同，crate Rust 源码和该提交原始文件逐字节相同。

- 官方仓库：[Nayuki QR-Code-generator](https://github.com/nayuki/QR-Code-generator/tree/720f62bddb7226106071d4728c292cb1df519ceb)。
- 官方 crate：[qrcodegen 1.8.0](https://crates.io/crates/qrcodegen/1.8.0)。完整 crate 15014 字节，SHA256 `4339fc7a1021c9c1621d87f5e3505f2805c8c105420ba2f2a4df86814590c142`，与 Cargo.lock 相同。
- 该 Git 提交 TypeScript 源码转换后作为主要矩阵参考；官方网站未标版本的 JavaScript 资产仅额外交叉验证，不据其 URL 推定版本。
- Naive UI 2.45.3 完整 tgz 9353666 字节，SHA256 `66d5641c5a47ef3422cad2fa427f404c89392a3ea5e7184f43ebe1cf01be7709`；SHA1 与 SHA512-SRI 同时核验。参考成员为 `package/es/qr-code/src/qrcodegen.mjs`，SHA256 `825f8418707bfd0f67a585daa788ece43b39d53f08c995260bf8968826da564d`。
- qrcodegen 使用 MIT 许可，没有运行依赖或构建依赖。Apex 只新增一个固定版本的纯 Rust 包，不执行 npm、上游安装脚本或上游构建脚本。

所有捕获文件长度、摘要与身份在 [source-lock.json](source-lock.json)。参考缓存位于 `target/reference/latest-2026-12-11/qrcodegen/` 及同级 `ecosystem/`；只读探针要求先恢复锁定字节，动态 registry 元数据和未标版本网站资产不能当作未来重新下载仍相同的保证。

## 实现契约

公共入口同时从 `apex_components::widgets` 和既有 `widgets::catalog_v2` 再导出。

- `QrCodeModel::encode(payload, module_count)` 改为 `Result`，固定模块数必须为 21–177 内的 `21 + 4k`；最低 Low 纠错，允许编码器用剩余容量提升纠错。非法尺寸与载荷超容量均返回错误。
- `encode_text(payload, correction)` 选择最小标准符号，提供 Low / Medium / Quartile / High 四档最低纠错。文本包括空串、数字、字母数字、UTF-8、NUL 与组合字符。高级版本范围、mask、boost 与二进制探针入口保持私有。
- `size()` / `modules()` 返回不含 quiet zone 的完整行优先矩阵。
- `QrCodeRenderOptions` 默认每模块 4 像素、四模块 quiet zone、黑白不透明 sRGB。整数模块大小、quiet zone 和现有 `Color` 可配置；不拒绝低对比、反色或较小 quiet zone。过小 quiet zone 可能降低扫描能力。
- 图形使用完整 RGBA 像素、整数模块边界和单张图像资产。尺寸限制来自现有 Bitmap 后端的 1–4096 像素边界，零模块像素及溢出返回错误。
- 每模型共享 `Arc<Mutex<Option<(options, Bitmap)>>>`，最多缓存一张图像。像素计算在锁外执行；并发相同配置最终复用同一资产，改变配置会替换缓存。模型保持 Send / Sync。
- `qr_code_view` / `qr_code_view_with_options` 返回 `Result<Element, QrCodeError>`，使用真实 Image role 和描述，限制 flex shrink 以保持方形；调用者可覆盖无障碍标签。

唯一旧调用者 `crates/apex-components/tests/v2_widgets_and_views.rs` 已迁移到 `?`。

```rust
use apex_components::widgets::{QrCodeCorrection, QrCodeModel, qr_code_view};

let model = QrCodeModel::encode_text("https://apex.dev", QrCodeCorrection::Medium)?;
let view = qr_code_view(&model, &config)?.accessibility_label("扫描二维码打开 Apex");
```

## 差分与 Windows 验证

`input.tsv` 的 105 个输入包括全部 40 个版本、四档纠错、八种 mask、boost 开关、UTF-8 与二进制、六个容量失败和五个非法参数。`matrices.tsv` 保存完整矩阵，非抽样 finder pattern；`pixels.tsv` 保存四张完整 RGBA，包含默认黑白和自定义颜色、不同模块像素及 quiet zone。

Windows 本阶段结果：

- `python evidence/parity/qr-code/audit-sources.py`：完整归档、身份、许可、零依赖及源码字节通过。`python -O ...` 按设计退出 1，防止禁用断言。
- `node --check evidence/parity/qr-code/probe.mjs` 与默认只读探针：通过，三份参考编码器的 105 项完整矩阵/错误一致，四份完整 RGBA 夹具未过期。Node 的 TypeScript 转换实验性提示不影响结果。
- 设置 `CARGO_INCREMENTAL=0` 后的 QR focused 单元测试：7 项通过，含 94 份成功矩阵、6 容量失败、5 非法参数、4 份完整 RGBA、固定与自动入口、尺寸/颜色、缓存淘汰、跨线程共享、真实单个 ImageQuad、Image role/label 和重复构建场景 revision 不变。
- 最终 `apex-components --all-features --lib`：45 项通过，包含上述 QR 7 项与既有大文件编辑器 6 项。
- 现有 `v2_widgets_and_views` 调用者集成：2 项通过；`v5_perf_and_token_lint`：2 项通过。这两项场景门禁不替代原生帧率验收。
- `apex-macros --test workspace_no_pub_fields`：1 项通过；`apex-components --all-targets --all-features` Clippy `-D warnings` 和组件 fmt check：通过。

Windows PowerShell 复现组件检查：

```powershell
$env:CARGO_INCREMENTAL = '0'
cargo test --locked -j 1 -p apex-components --all-features --lib
cargo test --locked -j 1 -p apex-components --all-features --test v2_widgets_and_views
cargo test --locked -j 1 -p apex-components --all-features --test v5_perf_and_token_lint
cargo test --locked -j 1 -p apex-macros --test workspace_no_pub_fields
cargo clippy --locked -j 1 -p apex-components --all-targets --all-features -- -D warnings
cargo fmt -p apex-components --check
```

工具捕获的原始输出文字保存在 [checks/](checks/)，仅统一为 LF，并合并同一命令分次返回的输出；没有为生成日志重新执行检查。命令、环境、工具退出码、完整字节数与 SHA256 见 [checks-manifest.json](checks-manifest.json)。空输出的语法/fmt 检查也保留 0 字节记录。Node 记录在 Apex 测试开始前捕获，其 `Apex ... not run` 只说明参考探针当时不执行 Apex；Apex 后续结果在独立 Rust 日志中。

首次增量编译的 rustc.exe 退出 `0xc0000005 / STATUS_ACCESS_VIOLATION`，没有 Rust 源码诊断；关闭该命令增量编译后上述测试通过。此记录不视为源测试通过，也不掩盖环境问题。

首次 Clippy 另外发现既有 `large_code_editor.rs` 测试的 6 处 `unwrap_err()`。按根任务授权改为显式错误类型断言，保留所有页内容、原文件和 IME 检查；生产编辑器行为不变。根任务已将该文件单独提交为 `964227b`，其源码身份在 `apex-source-lock.json` 的 `test_lint_files` 内单列。

## 尚未实现或验收

- Naive `size` / `padding` 的精确 CSS 盒模型、像素取整与任意数值规则；目前整数模块配置是明确的原生图形子集。
- CSS 颜色字符串、alpha、容器背景与 canvas 背景的透明叠加；现有 `Color` 类型仅是不透明 RGB。
- SVG 输出、图标源/大小/背景/圆角、异步图标加载及更新。
- 主题覆盖、继承 attrs/style 和全部组件无障碍契约的正式差分。
- [后续 Windows 原生全像素核验](native-windows/README.md)已通过四例 × GPU/软件共八次窗口测试，并修复分数 DPI 图像采样；原阶段资产/场景结果保持独立身份。外部 QR 解码器扫描尚未验收。
- 整体性能帧率、其他组件、水印和上传：不在本阶段通过范围。

提交 `755523e` 的 `component-catalog` 是此修改前的冻结源码定位快照，QR 的旧声明位置/哈希已过期；按根任务要求不重写其 9.8 MB 清单。本阶段现有声明改为 `crates/apex-components/src/widgets/qr_code.rs`，`catalog_v2.rs` 保持再导出。最终源码身份另记 [apex-source-lock.json](apex-source-lock.json)。
