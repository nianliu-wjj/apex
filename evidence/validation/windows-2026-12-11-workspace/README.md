# Windows 全工作区测试与原生正确性补测

`cargo test --locked -j 1 --workspace --all-targets --all-features --no-fail-fast` 退出码为 0。[原始输出](workspace-tests-final.txt)共 331 个结果记录，累计 **905 passed、0 failed、9 ignored**。这是输出记录求和，可能包含子进程的嵌套结果，不能解释为 905 个独立功能或完整覆盖率。非法 manifest 的 CLI 用例按预期打印 `missing.toml` 错误，测试套件仍通过。

本次完整工作区运行对应生产源码 `10f10fb`。之后的 mitt/CPUI/组件目录提交仅添加证据；Pinia 动态工厂另有 [apex-app 全目标/全功能 78 通过、1 忽略](../../parity/pinia/state-factory-checks/verification.json)。本记录不包含之后的 QR 和 CPUI 生产补丁，不能给新的改动作完整工作区通过证明。

九个默认忽略项中，Windows 原生 GPU 的五个正确性用例已显式执行并 **5/5 通过**，验证路径、四边形/图像/字形、保留模式损伤、隐藏原生 surface 生命周期与纹理页；[输出](gpu-ignored.txt)含 surface 子进程的一条重复结果，实际父套件计五项。原生隐藏桌面窗口回调、派发和关闭用例 **1/1 通过**，见 [输出](platform-ignored.txt)。图像剪贴板此前已由 [保全并恢复剪贴板的专用 Windows runner](../../parity/gpui/clipboard-windows-2026-12-11/README.md)通过，本组没有直接执行会改剪贴板的忽略用例。路由复杂度与一万粒子 release 墙钟探针仍未执行。

`cargo build --locked -j 1 --release --bin apex-workbench` 在生产源码 `79431f1` 通过，见 [构建输出](release-workbench-final.txt)。Pinia 工厂不在该工作台的依赖链中；release 文件大小与摘要见 [verification.json](verification.json)，对应 [120 Hz 严格提交基线](../../performance/windows-2026-12-11-strict-120/README.md)，GPU/软件五轮均失败。测试正确性与性能验收分别记录。

[verification.json](verification.json)保存范围、命令、退出码和原始日志摘要，[rustc.txt](rustc.txt)保存 Rust 1.96.1、x86_64-pc-windows-msvc 编译器身份。此记录没有运行全工作区 Clippy、doc tests 或 macOS/Linux 原生测试；后两平台按用户要求留待各自系统实测。功能全覆盖和连续全面复检门禁仍未通过，**0/3**。
