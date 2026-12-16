# Apex 威胁模型（THREAT_MODEL）

> 更新日期：2026-12-16 · 对应路线图 §8.14

## 1. 信任边界与资产

- **不可信输入边界**：用户打开的 Markdown/HTML/SVG/图片/字体文件、终端子进程 ANSI/Sixel/OSC 输出、剪贴板/拖放载荷、IPC 帧、第三方主题 JSON 与 JS 插件脚本。
- **保护资产**：宿主进程内存安全、本地文件系统隔离、加密配置密钥与应用更新完整性。

## 2. STRIDE 威胁与代码级缓解

| 类别 | 威胁场景 | 已落地的代码级缓解 |
|---|---|---|
| **Tampering** | 篡改增量更新包或回滚旧版本 | `apex-cli::signer` / `trust` Ed25519 证书链 + 吊销列表 + `TransactionalUpdater` 备份回滚 |
| **Spoofing / Injection** | SVG/Markdown XSS、危险 `javascript:`/`file:` URL | `apex-markdown::sanitize_svg`/`sanitize_html`/`sanitize_url` + `webview_ext::is_safe_custom_scheme` |
| **DoS / OOM** | 畸形图像炸弹、超大 Sixel、深层递归视图、超大 IPC 帧 | `apex-assets`（≤32MiB / ≤4096px）、`apex-terminal::sixel`（≤2048px）、`view!` 深度限制（128 层）、IPC 64 MiB 上限 |
| **Information Disclosure** | 日志泄露凭据、明文存储设置 | `apex_log::redact()`、`SettingsStore` ChaCha20-Poly1305 随机 nonce 加密 |
| **Elevation of Privilege** | 路径穿越读取任意文件、JS 插件越权 | `canonicalize` 根目录白名单校验、`PluginPermissionSet` 最小权限 ACL、QuickJS 预算限制 |
