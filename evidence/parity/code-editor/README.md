# CodeEditor：首屏 Rust 语法着色

`CodeEditor::new_rust` 复用编辑内核的 Rust 词法着色器，将可见字节范围的主题色交给一次文本整形；字形遮罩可重用，色彩不进入遮罩键。普通 `CodeEditor::new` 不启用着色。测试覆盖 UTF-8 切片、IME 预编辑片段不继承词法色、遮罩复用、基础光标/选区几何、编辑/撤销与主题切换。当前只着色前 64 KiB 中读完的行，不是完整 Rust 语法、增量分析或磁盘编辑。

## Windows 可见窗口

2026-12-11，Windows x64 25H2（26300.7760），144 DPI，客户区 795×363 物理像素。`dev` 示例产物 SHA-256：`592cead2f2c53c1884fddddeff2e55097e4ad488ba567b7ad4d8482de58d18e2`。程序退出时确认实际呈现帧；软件模式无 GPU 提交，DX12 模式有 GPU 提交且不允许回退软件。

| 后端 | 原始图与收据 | 第二行的确切主题色像素 |
| --- | --- | --- |
| 软件 | [初始](software-opened.png) → [编辑](software-edited.png)，[收据](software.json) | 注释 302 → 0；关键字 0 → 86；数字 0 → 42 |
| DX12 | [初始](dx12-opened.png) → [编辑](dx12-edited.png)，[收据](dx12.json) | 注释 302 → 0；关键字 0 → 86；数字 0 → 42 |

脚本确认自启动窗口的 PID，去掉行号区域后取样；对该窗口投递鼠标点击和 Home、Delete、Delete，去掉第一行的 `/*`，验证第二行从注释变为关键字及数字着色。初始截图还核验了第三至五行的关键字、字符串和数字。该场景不度量耗时，也不替代真实输入到像素、原生 IME 或滚动验收。

```powershell
cargo test --locked -j 2 -p apex-text -p apex-editor -p apex-components -p apex-runtime --all-features --lib --tests --no-fail-fast
cargo build --locked -j 2 -p apex-runtime --example code_editor
# Windows 已登录桌面，Python + Pillow 12.3.0；输出目录须不存在。
python -B scripts/check-code-editor-windows.py target/debug/examples/code_editor.exe target/code-editor-windows-sw-rerun --software
$env:WGPU_BACKEND = 'dx12'
python -B scripts/check-code-editor-windows.py target/debug/examples/code_editor.exe target/code-editor-windows-dx12-rerun --gpu
```

上述 Rust 回归共 393 项通过。**只验证小型内存文档；没有取得 100 MB 整体编辑器 RSS 或 3.9 GB 可编辑首屏的门槛数据。**
