# GPUI 图像剪贴板：Windows 阶段验证

**2026-12-11 的图像读写阶段已通过 Windows 原生验证**：2 × 2 的 RGBA 像素含完全透明和半透明通道，系统剪贴板读回的尺寸及全部 16 字节相同，返回数据拥有自身内存；错误长度的写入被拒绝后，系统中的原图仍保持不变。测试开始时的 **4 种原始剪贴板格式全部按原始字节恢复并核对一致**。本阶段不计为 GPUI 全部功能、九框架全部功能或性能帧率达标；完整复检连续成功次数仍为 **0/3**。

实现为现有 `Clipboard` 添加 `read_image` / `write_image`，重导出 arboard 的 `ImageData` 为 `ClipboardImage`，并由 `SystemClipboard` 调用同一跨平台后端。写入前检查非零尺寸、尺寸乘积及四通道字节数的溢出和精确长度；错误在后端清空系统内容前返回 `ClipboardError::ConversionFailure`。自定义文本宿主的默认图像方法返回 `ClipboardNotSupported`，现有文本编辑调用保持兼容。

| 检查 | 本轮结果 |
| --- | --- |
| `cargo test --locked --offline -j1 -p apex-platform --lib clipboard` | 2 通过，1 原生测试默认跳过；覆盖零尺寸、两阶段乘法溢出、长度偏差、借用/自有 RGBA 与文本宿主兼容 |
| `cargo test --locked --offline -j1 -p apex-runtime --lib clipboard` | 4 通过；覆盖文本剪贴板写入失败、IME/失焦、密码、复制剪切和粘贴路径 |
| STA 保存程序运行指定原生测试 | 1 通过；确认系统尺寸、RGBA、读取数据所有权和拒绝错误写入后的原图 |
| 恢复测试前的系统剪贴板 | 4 原格式，全部原始字节一致；剪贴板内容只保存在进程内存 |
| `cargo clippy --locked --offline -j1 -p apex-platform -p apex-runtime --lib --tests -- -D warnings` | 通过，0 warning；保持现有门禁 |

原生系统为 `Microsoft Windows NT 10.0.26300.0`，结果时间为 `2026-12-11T08:29:09.3851796Z`。最终保存程序 SHA-256 为 `70d81ca765189c44c5418b9e3b29a5f30e13ed87256df8540a1d2c9257b8c97b`；对应测试二进制 SHA-256 为 `782255363b7db874e78e248153cb2a3a81f54ff2d6d987cd65bd87c6e08abb48`。保存程序包含启动前的序列检查，已复测正常流程；其 C# 自检验证固定 DIBV5 像素识别，结果自检拒绝零测试通过，路径检查拒绝不存在或在 workspace `target` 外的二进制。

[verification.json](verification.json) 保存范围、命令结果、源文件身份、依赖差异与产物哈希。[result.json](result.json) 为最终保存程序的实际输出；[native-stdout.txt](native-stdout.txt) 记录真实测试结果，[native-stderr.txt](native-stderr.txt) 为空。原始剪贴板内容及其哈希均未写入证据文件。本目录的哈希产物通过局部 Git attributes 保留原始字节；源码哈希记录验证时的工作区原始字节，换行转换会改变其身份，不能将换行后的文件误认为同一原始字节产物。

## 复跑与恢复范围

```powershell
cargo test --locked --offline -j1 -p apex-platform --lib clipboard
cargo test --locked --offline -j1 -p apex-runtime --lib clipboard
cargo test --locked --offline -j1 -p apex-platform --lib clipboard --no-run
powershell.exe -NoProfile -STA -File scripts/test-clipboard-windows.ps1 -TestBinary D:/apex/target/debug/deps/apex_platform-24ffe0b802d6ca93.exe
```

测试二进制名称由 Cargo 输出决定，必须使用本次构建的真实路径。原生测试默认 ignored，直接绕过保存程序执行时缺少 `APEX_CLIPBOARD_NATIVE_TEST=1` 会在接触剪贴板前失败。

保存程序只在全部现有格式均能按 HGLOBAL 原始字节读取和保存时启动；原生对象格式、无法读取的数据或超出大小限制的内容会使测试停止。启动前重新核对系统序列，避免覆盖准备期间的新复制内容。恢复前识别固定测试图像并核对序列，再在打开的系统剪贴板内恢复全部格式并逐字节验证；发现更新内容时拒绝覆盖它。

这些检查**不能消除测试写入期间全部系统剪贴板并发竞争**。本轮证据仅证明实际记录中的全部原格式恢复成功；其他进程仍可能在测试读写间更新剪贴板，保存程序会据可观察的序列及图像身份停止相关操作并报告错误。若无法安全保存恢复，不应给该次原生测试记为通过。

## 依赖与未完成项

已开启现有 `arboard 3.7.0` 的 `image-data` feature，保留 `wayland-data-control`；锁文件仅新增 `fax 0.2.7` 和 `tiff 0.11.3`，既有包版本未升级。`image 0.25.10` 及既有 Apple 图形桥接依赖被复用；TIFF 为 macOS 图像后端所需的目标依赖。本轮只编译和实测 Windows，macOS / Linux 保留同一后端实现，尚未实测。

仍须补齐或独立验收：跨应用图像互通、图片粘贴到具体 UI 控件、字符串元数据、多条目和文件剪贴板写入；GPUI 的屏幕捕获、系统凭据、温度/电源状态等其余功能；九框架和全部组件生态的完整功能映射；性能、帧率及连续三次完整复检。
