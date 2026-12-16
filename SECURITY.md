# Apex 安全策略（SECURITY）

## 代码与内存安全约定

1. **零非安全核心**：工作区核心与上层 crate 均强制 `#![forbid(unsafe_code)]`；仅平台原生桥白名单 crate（如 `apex-macos`）按需局部审计放行并附 `// SAFETY:` 不变量说明。
2. **零 Panic 生产路径**：全局启用 `clippy::unwrap_used`、`expect_used`、`panic`、`todo`、`print_stdout`、`print_stderr` 为 `deny`，`missing_docs = "deny"`。
3. **不可信输入边界**：
   - 图像解码（`apex-assets`）：单文件 ≤ 32 MiB，单轴 ≤ 4096 px；
   - Sixel 终端解码（`apex-terminal`）：单轴 ≤ 2048 px；
   - SVG / Markdown / HTML / URL（`apex-markdown` / `apex-canvas`）：经白名单消毒剥离脚本、内联事件及危险 scheme（`javascript:`/`data:`/`file:`/`vbscript:`），本地路径经 `canonicalize` 防止路径穿越；
   - IPC 帧（`apex-app`）：单帧严格限制 ≤ 64 MiB；
   - 敏感配置：`SettingsStore` 使用 ChaCha20-Poly1305 随机 nonce 加密，密钥由外部注入不落盘；日志敏感内容经 `apex_log::redact()` 脱敏；
   - 发布更新：Ed25519 签名验证 + `TrustStore` 证书链与吊销校验 + 原子备份回滚。
4. **供应链门禁**：CI 强制运行 `cargo deny check`（配置见根目录 `deny.toml`）与 `cargo audit`（`.cargo/audit.toml`）。

## 漏洞报告

如发现安全问题，请通过仓库 GitHub Security Advisories 私密提交复现步骤、受影响版本与修复建议，避免在公开 Issue 披露未修复利用细节。
