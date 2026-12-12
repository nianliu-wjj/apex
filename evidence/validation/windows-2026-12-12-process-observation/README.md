# Windows 当前进程观察与 Watermark 身份说明

2026-12-12 10:03:44（UTC+8），通过 Windows Toolhelp32 只读取得当前进程名、PID、父链和线程数。原始 stdout/stderr、实际退出码及采集源码均保存；没有读取命令行或修改任何进程。

当前观察中，Rust Analyzer 23512 的父链经过 Code.exe 22112、Code.exe 21312、Code.exe 11928；它发起的 Cargo 与根任务测试的 Cargo 父链分别记录。根任务 Cargo 32312 来自 Python 45552、PowerShell 44928、Codex 41808。此时正在编译 Floem 的功能回归，观察不作为性能通过证据。后续帧率测试仍需排除实际编译负载。

Watermark native-001 的原采集只记录遮挡 HWND 66976，根随后看到了 Chrome Legacy Window 标题、Chrome_RenderWidgetHostHWND 类和 PID 21312。原归档 README 的“根现场认定为 Chrome/PID 21312”属于当时推断：这些 Chromium 窗口信息不足以证明 Chrome 浏览器身份。本次父链观察显示 PID 21312 当前为 Code.exe；本次观察的时间晚于遮挡采集，不能独自证明遮挡时完整身份或消除 PID 复用可能。该身份保持未证实，原 292 次遮挡拒绝、缺少截图和该例无点击激活的结果均继续失败。

原 Watermark 冻结目录及其 manifest 保持原字节；这里单独保存后续说明，不刷新历史记录、像素门禁或 0/3 完整复检状态。
