# CPUI Fluent 翻译核心接入与 Windows 验证

2026-12-11。本阶段接入真实 Fluent 核心，保留旧 `I18n`、`NamespacedI18n` 和默认 feature。新增 `apex-app/i18n-fluent` 可选 feature；本目录只证明下述核心行为与局部 Windows 验证。九框架、完整组件生态、原生性能及连续三次完整验收仍为 **0/3**。

官方框架基线为 CPUI 0.2.1，固定提交 `4715737c9184addf1b7f8532bb0166b3d21c8ff3`。完整框架身份与未完成分母继续见 [上级清点](../README.md)、[原始验证](../verification.json)。本次不修改它们的接入前快照。`official-contract.json` 保存本次读到的真实 CPUI `i18n.rs` 身份及对应契约位置。

核心现已提供：

- `Translations` 多文件、多 namespace、规范化语言标记、第一语言 source、真实整 entry 覆盖；消息与 term 共用 ID 的覆盖也与官方 bundle 一致。三个输入 API 用 `Box<FluentDiagnostic>` 返回错误，避免大 `Result` 错误载荷；旧 API 不变。
- 严格 `build` 拒绝诊断及无 source pattern；显式 `build_with_diagnostics` 保留有效段与全部诊断。有规范化 source locale 时，空、仅注释或全坏 FTL 可以安装，找不到文本时显示原 ID。完全无 locale 输入仍拒绝。
- 真实 `FluentArgs`/`FluentValue` 数字、plural/select、term 局部参数、消息/attribute、官方 `NUMBER` built-in；关闭 isolation marks，与 CPUI 复制参数契约一致。当前模式缺少 value/attribute 才逐项 source fallback，格式错误不被 fallback 隐藏。
- 共享线程安全 catalog/语言状态、可观察语言与内容 revision、已有 Message 读取新状态；同匹配、未匹配、同内容重装和仅资源名变化不增 revision。资源名变化仍更新诊断来源。
- 真实解析位置及 resolver 诊断；完整 entry、变量、缺失引用和循环检查。Apex 引用图使用 heap DFS 与 `(pattern, scope)` memo；唯一 ID 插入不再重复扫描既有 map。真实覆盖仍按 map 大小清理，不宣称任意输入都线性。

直接 optional 依赖精确固定为 `fluent-bundle =0.16.0`、`fluent-syntax =0.12.0`、`fluent-langneg =0.13.1`、`unic-langid =0.9.6`。langneg 0.13.1 是该 CPUI/bundle 的兼容契约，不称作 langneg 最新 0.14.2。默认 langneg 的 mock likely-subtag 表不补全 `zh-TW` 为 `zh-Hant`；最终范围匹配遵循可用语言顺序，测试显式记录此行为，同时验证带 script 的规范化 Lookup、请求优先级与未匹配 revision。

`dependency-and-source-identity.json` 记录锁文件前后身份、九个新增包的实际 registry checksum、VCS、license expression、依赖与全部 139 个归档文件字节/hash；`source-files.tsv` 提供便于复核的同一清单。现有外部包记录无删除、升级或变化；只有 `apex-app` 增加四个可选直接依赖。各 registry 归档校验和与 Cargo.lock 一致，139 个解包源文件与归档逐字相等。`licenses/` 保存许可证原字节：langneg 的归档未包含许可证，使用其固定官方提交已核对的 blobs；intl_pluralrules 的归档也未包含许可证，使用 `.cargo_vcs_info.json` 对应官方固定提交完整归档，原始 manifest 与四个 README/src 文件逐字相等，取出真实 `intl_pluralrules/LICENSE-APACHE`、`LICENSE-MIT`。GitHub API 403 和错误根目录文件路径 404 的失败输出保留，没有伪称完成 API tree 比较。

Windows 验证与每次原始输出、exit code、命令见 [verification.json](verification.json) 和 `checks/`。最终聚焦为 15 项全通过，含两语言各 8,193 消息长链、空/全坏 source、真实数值/terms、source fallback、跨线程克隆和 message↔term 覆盖。全目标、全 features `apex-app` 测试为 93 通过、1 项已有忽略；Clippy `-D warnings` 和三份 owned Rust 源码格式检查通过。应用层回归与 Clippy 只记录执行时的依赖 snapshot；runtime/Watermark 正在独立并行变更，不能称最终 worktree 的全部依赖已验证，整合后由根代理重新回归。核心六路径保持稳定，最终核心聚焦结果有效。首次聚焦 13 通过/2 失败来自候选夹具对默认 langneg 与未闭合 FTL 恢复的错误预期；夹具改用官方实际契约，并用固定 UTF-8 byte offset、Unicode scalar line/column 断言解析诊断。首次 Clippy 报大 Err 载荷，随后仅装箱三个新增输入 API 的错误分支。全部失败与修正后输出同时保存。

限制与后继仍存在：

- 本核心尚未注册 UI 弱订阅、没有实际唤醒 ViewHost，也未接入多窗口语言传播、关闭窗口回收和原生桌面可视更新。读取 revision 不是 UI wake 的证据。
- 系统 preferred language list、框架自带文案、日期/RTL UI 及组件 locale 仍需后续实现。官方 bundle 的 `DATETIME` 为 TODO，不能将 `NUMBER` 称作全部函数；未新增用户函数注册或私造 DATETIME。
- 静态 signature 检查没有重实现 resolver 的全部 nested term 局部状态语义；循环/缺失引用的 incomplete 结果不用于声称变量 parity 已证明。任意 AST 深度仍由官方 parser/runtime 处理。本次长链验证只覆盖新增图遍历与官方运行时的实际 placeable 限制。
- 只运行 Windows。本阶段没有 macOS/Linux 实测、原生 UI、帧率/显示刷新率、完整框架或组件生态验收；局部单元测试成功不能计入完整验收的连续成功次数。

`.gitattributes` 对本阶段文档和 TSV 使用 LF；JSON 元数据、`checks/` 与 `licenses/` 标记 `-text`，保存原始元数据、输出和许可证字节。首次 Git 存储复核发现五份 JSON 被换行转换，随后修正属性并重新核对全部存储产物。`artifact-manifest.sha256` 排除自身，包含本目录全部其他文件。`source-identity.json` 保存最终六个 owned 生产路径的原字节及 LF hash；它与原有 CPUI 接入前 snapshot 分开。
