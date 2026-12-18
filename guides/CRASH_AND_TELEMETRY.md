# Apex 崩溃诊断、日志脱敏与零遥测策略（CRASH_AND_TELEMETRY）

> 更新日期：2026-12-18 · 对应 `SUPPLEMENT_AND_OPTIMIZATION.md` §3.8 / 路线图 #83 / #100

## 1. 默认零遥测原则

- Apex 运行时与全部 28 个库 crate **默认不发起任何外联网络请求、不采集遥测、不上报使用统计**；
- 任何应用若需要可选诊断上报，必须显式获得用户同意并提供一键关闭开关。

## 2. 本地崩溃与故障上下文归档

- **`apex-log::RecentRing` + `FaultContext`（#100）**：在内存中以有界环形缓冲保留最近 N 条结构化日志与交互快照（绝不无限增长）；
- **脱敏要求**：所有落盘的故障报告必须经过 `apex_log::redact()` 过滤令牌、密码、密钥与 `ProxyConfig` 凭据（`user:pass@host` 脱敏为 `***@host`）；
- **推荐本地落盘路径**：
  - Windows：`%LOCALAPPDATA%\Apex\logs\`
  - macOS：`~/Library/Logs/Apex/`
  - Linux：`${XDG_STATE_HOME:-~/.local/state}/apex/logs/`
- **Panic 隔离**：业务事件订阅回调经 `apex_components::EventSubscriptionBus`（`catch_unwind`）隔离，避免单个业务监听器异常拖垮主事件循环。
