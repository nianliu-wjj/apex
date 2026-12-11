# 当前多窗口 runtime 下的 Apex App 独立回归

这是 2026-12-11 多窗口源码应用后的新执行记录，不刷新此前 Fluent binding 归档或其提交 `16f9254` 的执行身份。

`round-004/` 四个命令全部退出 0：Apex App 所有目标/所有特性测试、严格 Clippy、启用 `i18n-fluent` 的 `fluent_view` 示例构建，以及五个所属 Rust 文件的格式检查。测试日志实际为 **103 passed、1 ignored、0 failed，41 个测试程序**。忽略的是 `nested_alias_link_resolution`，原因是 `local timing probe; no machine-independent threshold`；原文保留在 `round-004/app-tests.txt`。参数、合并 stdout/stderr 原始日志和每命令退出结果均独立保存，没有复用旧日志。

`source-before.json` 与 `source-after.json` 的 672 路径字典相等，并且与 `frozen/source.json` 及主目录多窗口冻结 source JSON 的原始字节完全相等；共同 SHA-256 为 `7c4bac87319ac52174b9c9c592ccc2cd381afad1200be5ecbc7312ac442cd54c`。六个 Fluent binding 生产路径另保存 raw/LF 源码及清单，归档时严格匹配执行字典。

`native-003/` 是新冻结 `windows-2026-12-11-fluent-binding-v4` 产物的四个独立进程，各自退出 0、未超时，按所属 PID 和唯一标题实际观察到可见窗口。GPU normal/register-race 的可见样本数为 58/58，Software 为 28/27。样本是约 10ms 窗口轮询，不是呈现帧数。

stdout 保存实际 mounted label 的 English、Français、Updated Français 变化以及各组呈现后端；注册竞态组允许首次布局直接读到 Français，不要求先出现 English。示例通过 tracked message、工作线程 locale/资源替换、注册竞态、200ms 空闲观察及关闭后弱句柄的断言。日志中的最终相同 label 呈现同样保留，不能据此声明零重复呈现、显示帧率或像素一致。

`frozen/binary.json` 保存新 EXE 身份：18,062,336 字节，SHA-256 `41f853a459d08db62de2ba24650087232aab1433648a361da8bae3fec1e0d950`。本归档只复制冻结 JSON，不复制/提交 EXE，也不执行 EXE。该 debug 示例不是 release 大小验收。

`runners/` 保存本次执行所用目标 runner、冻结脚本和 collector 的当前原始字节，其中 collector 已指向 v4；主目录 `collector-support/` 保存其导入的 Win32 辅助脚本及归档时身份。复制这些文件不补造缺失的执行时辅助脚本独立快照。主目录只读 verifier 同时检查本附录的原始字节、实际退出结果、源码关联、测试统计、四组窗口记录和新冻结身份。

本附录仅验证现有单窗口 Fluent 示例在新 runtime 下继续工作。两个真实 Fluent 共享状态窗口、原生遮挡/恢复、macOS/Linux、120/144/165/180Hz、物理显示及像素参考仍待后续阶段。
