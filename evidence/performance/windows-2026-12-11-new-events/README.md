# 到期重绘在事件批次开始时请求

Windows 的 winit 计时器唤醒先进入 `new_events`，随后派发消息、进入 `about_to_wait`。Apex 原先只在最后一阶段请求到期重绘，Windows 的绘制消息需要下一次消息循环处理。现单窗口和多窗口都在 `new_events` 请求到期重绘，并复用原有私有截止时间逻辑；`about_to_wait` 仍设置 Wait / 最早 WaitUntil。

请求保持合并，实际 normalized Redraw 才清 pending，未来截止时间不提前请求，取消与逻辑遮挡不持续唤醒。单窗口先确认 Window 存在再查询应用截止时间，避免初次 `new_events` 在 Ready 前访问应用状态。没有新增计时器、轮询或改变目标刷新率、原生提交完成间隔与严格连续掉帧判据。

[Windows 验证记录](verification.json)：平台全目标/全功能测试 **27 通过、0 失败、2 忽略**，Clippy `-D warnings` 通过；指定原生隐藏窗口测试 **1/1 通过**。原生测试共享唯一 EventLoop，验证初始 Ready 防护、未来/到期、重复请求、实际 Redraw 清除、取消、逻辑遮挡与两窗口独立 pending/最早截止时间；另由真实 25 ms WaitUntil 的 `ResumeTimeReached` 验证请求已在 `new_events` 内出现，并隔离 `about_to_wait` 回退。25 ms 是触发配置，不是机器无关的响应时限门禁。原始 [单元/集成](platform-tests.txt)、[Clippy](platform-clippy.txt)、[原生](platform-native.txt)日志及源码 SHA 已保留。

静态时序和正确性测试只能说明减少一次消息循环往返。当前 [release 120 Hz 严格基线](../windows-2026-12-11-strict-120/README.md)不含本改动且 GPU/软件五轮均失败；性能收益必须由新源码、新二进制和同条件原生样本验证。本组未直接运行图像剪贴板忽略用例，未测物理扫描/输入或 macOS/Linux 原生行为。完整功能/性能复检仍为 **0/3**。
