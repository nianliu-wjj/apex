# 共享 Fluent 双窗口 Windows 验收

本阶段复用现有 Fluent core/binding 与真实多窗口 ViewHost，仅新增 `fluent_multi_view` 样例和必要的 Cargo feature 条目，没有新增依赖。两窗各有独立响应图、observer 与弱帧请求器，共享语言及资源；实际挂载标签经过 English、Français 和替换资源更新。第一窗独立关闭后，第二窗继续更新并独立关闭。

最终 675 路径源码快照下，应用测试 103 通过、1 项已有忽略，42 个测试程序；Clippy、示例构建和格式检查均通过。Windows GPU 与 Software 两组原生进程均通过，分别记录 49/30 次两窗同时可见及 27/25 次仅第二窗可见的真实 HWND/PID 观察。登记前资源变更补偿、固定 revision 不重复转移、200 ms 无额外 Frame callback、关闭后的弱请求失效和最终 FrameStats 断言均在真实运行中执行。

首轮构建检查通过，但原生启动时发现法文缺少 `race` 消息，被真实 catalog 完整性校验拒绝。首轮原始源码、二进制身份及两组失败 stdout/stderr 留存；随后只补齐该法文消息，第二轮全部通过。原始候选的 33 项 artifacts 保持不变。

最终 debug EXE 为 18,078,208 B，SHA256 `8218010bb9ee1f0234ac9f560fe5abbfa9201a0125b3ac6c85b27333865ed366`。EXE 留在 target，不提交仓库。此样例没有证明像素对照、物理扫描输出、完整 CPUI/Fluent 功能或性能达标；完整复检仍为 0/3。

只读复核：`python -B evidence/parity/cpui/fluent-multi-view/verify.py`；暂存和提交后分别使用 `--storage index --source index`、`--storage head --source head`。复跑步骤见 `runners/run-checks.py` 与 `original-proposal/README.md`，必须使用新的输出编号，保留旧结果。
