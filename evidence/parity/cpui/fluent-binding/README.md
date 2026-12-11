# CPUI / Fluent：真实 UI 绑定阶段证据

截至 2026-12-11，本阶段把 Fluent revision 接入 UI-thread 的 Reactive Signal 和 runtime FrameRequester，真实 ViewHost 在后台 locale/资源替换后更新挂载标签。最终 apex-app 全目标、全特性 **103 项通过、0 失败、1 项既有忽略，41 个测试程序**；Clippy `-D warnings`、示例构建及 owned format 均退出 0。最终 GPU/software × 普通/注册竞态四组 Windows 原生运行全部退出 0，并有 PID 核对的可见自有窗口记录。此结论限定在本阶段，不代表完整框架、帧率或物理显示验收。

## 实际行为与限制

实际 locale 改变与资源替换在释放 core state 锁后通知 weak/RAII 订阅，重复或未匹配 locale 不 wake。每个 FluentBinding 的本地 Signal 跟踪消息读取；FluentBoundMessage 保留既有 Message 的即时 format/args 语义并添加视图追踪。observer 注册与 revision 捕获同锁，native requester 安装后补偿注册期间变更；关闭后不保活窗口，旧 Message/I18n/Namespaced APIs 保留。

原生示例的 `on_view_layout` 从 `Ui.find_by_key("title")/label` 读取真实挂载标签。正常模式初始、语言切换、资源替换三帧标签依次为 English、Français、Updated Français，完成阶段再呈现一帧，标签保持 Updated Français。注册竞态模式在初始呈现前已切到法语，因此只需三帧。原始 stdout 记录 backend、frames、GPU submissions，检查 200 ms idle 和 closed weak handle。记录验证真实挂载状态及原生呈现路径，没有像素参考比对、屏幕 OCR、物理扫描输出或输入到像素测量。Element 文本仍由 bound Message.to_string 转成字符串，不能据此宣称所有组件直接接收 Message 的完整 API parity。

## 保留的检查轮次

| 轮次 | app 全目标/特性 | Clippy | 示例构建/format | 说明 |
|---|---|---|---|---|
| round-001 | 退出 0 | 退出 101 | 尚未运行 | 原生例子 `nonminimal_bool`，原失败输出保留 |
| round-002 | 退出 0 | 退出 0 | 退出 0 / 0 | 修正布尔表达式后的稳定快照 |
| round-003 | 103 通过 / 1 忽略 / 41 程序 | 退出 0 | 退出 0 / 0 | 修正竞态最低呈现帧数后的最终快照 |

每个 round 的 source-before/source-after JSON 原字节相同，所有命令的 raw SHA 和退出码在 `checks.json`。原生 `native-001` 使用初始冻结二进制：普通 GPU/software 两组通过，注册竞态两组退出 1；错误为示例统一要求至少 4 帧，竞态从初始法语开始仅需 3 帧。保留该失败，修正后 `native-002` 使用最终二进制重新完整运行：

| 最终模式 | 退出 | PID 核对可见样本 | 末次帧数 | GPU 提交 |
|---|---:|---:|---:|---:|
| GPU normal | 0 | 82 | 4 | 4 |
| GPU register-race | 0 | 54 | 3 | 3 |
| software normal | 0 | 26 | 4 | 0 |
| software register-race | 0 | 25 | 3 | 0 |

`checks` 保存三轮 Cargo/format 原日志和两轮原生全部 stdout/stderr/result/summary。当前 `scripts` 是最后使用的 runner、collector、freeze 和 Win32 window helper 的 LF 可运行副本；`raw-scripts/*.raw` 保留对应脚本原始字节。原生 collector 的最后版本指向 v3；初次运行的实际命令与二进制身份以 native-001 原 result/summary 为准，不把最后 collector 反推成初次脚本身份。

## 固定源码、二进制与补丁

最终二进制在 `target/reference/windows-2026-12-11-fluent-binding-v3/fluent_view.exe`，**18,057,728 B**，SHA-256 `b353fbb339f67410514ef673df5270acd10623edad5dfd533d172d905ac5acad`。这是 `cargo build` 示例的 debug 二进制，不是 release 体积验收。初始冻结二进制 SHA-256 `a435a5c5ae18c5a3441c57345b89454f96e98e825a5ebc74913939cc1a4e5a44`。EXE 不收入 Git；两份 binary/source JSON 原字节保存在 `binaries`。

最终执行快照包含 **670 个源码/配置文件**，source JSON SHA-256 `c702f2f7727e1899d26a6e94175bee7dc30f38d061e7ace1272417559a353d4c`，冻结时 HEAD `3644d8cae39f4ff46632fb7eebc0a50f99b4a6b5`，dirty=true。这是当时 NSH/Watermark 阶段未提交的依赖快照；随后提交及后续 runtime 多窗口改动不刷新它。本目录仅把六个当前生产文件与该最终快照核对，不能要求 670 个历史文件等于后来整个工作区。

六个 owned 路径为 apex-app 的 Cargo.toml、src/lib.rs、src/fluent_i18n.rs、src/fluent_i18n/binding.rs、tests/fluent_binding.rs、examples/fluent_view.rs。`source/final` 保留实际原字节，`verification.json` 同时记录 raw 与 LF SHA；`source/base` 是初始三条既有路径，`source/initial-candidate` 保留六条初始候选。

初始审核 patch 为 **35,767 B**，SHA-256 `815f7a1c691ced346ad924503ea62311202991ff4168d68d6646cfc1f9fed132`。最终从 core 基线到六条实际源码的 patch 为 **36,529 B**，SHA-256 `21bc88792ec44e5976d800ad91bfff122b11f681707db577f9a63b5268a99236`；反向 apply --check 退出 0，仅验证字节未修改生产。`initial-to-final.patch` 单独展示实际纠正。较早 target verification 的 f13… 身份是旧静态候选，不是本次通过依据，作为 `proposal/older-target-verification.json` 原样保留。Core 的 `403667a` 和已有 fluent-core evidence 不改。

## 字节核验与 Git 存储

本地 `.gitattributes` 默认 `* -text`，原 JSON、日志、patch、源码快照和 raw scripts 不做文本转换；README 与可运行 Python 脚本明确 LF。`manifest.json` 固定所有受核验文件字节、SHA 和来源；`origins.json` 标识原样复制与脚本 LF 副本。只读 verifier 默认不刷新旧日志、不读后续整个工作区、不运行 Cargo/native，也不要求 target EXE 永久存在。

```powershell
python -B evidence/parity/cpui/fluent-binding/verify-artifacts.py
python -B evidence/parity/cpui/fluent-binding/verify-artifacts.py --production
# 根任务在 stage 后/commit 后逐个比较实际 Git blob 与已核验文件：
python -B evidence/parity/cpui/fluent-binding/verify-artifacts.py --git-index
python -B evidence/parity/cpui/fluent-binding/verify-artifacts.py --git-head
```

归档阶段的 worktree 验证不能代替 Git 存储验证，后两条由根任务在对应阶段执行。本阶段未提交、未重新运行 Cargo 或原生测试。

真正 native 多窗口共享 Fluent binding、系统语言/框架内置文案/date/RTL、全部组件消息输入、macOS/Linux、GPU/software 高刷 whole60、物理显示及完整九框架/生态验收仍未完成；三次完整复检仍 **0/3**。
