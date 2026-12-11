# CPUI 0.2.1 完整源码身份与待核验功能

2026-12-11 静态清点。范围是官方稳定版完整 Git 仓库，不以旧 REA 已读文件子集或现有覆盖台账作为功能分母。源码身份已核对；功能覆盖、性能和连续三次完整复检均未通过，本阶段成功次数为 **0/3**。

随后已接入 [真实软件 presenter 的损伤历史](damage-history.md)，局部 41 项测试和三 crate 全目标 Clippy 通过，含八项新增行为测试、864 次完整像素对比；[新源码与原始日志身份](damage-history-verification.json)独立保存。Windows native 仍完整 present，锁定 Win32 后端只给 age0/1，age2..5 仅模拟验证；局部 BitBlt、Fluent 和触摸选区等仍有缺口。下文 `apex-reviewed-source.sha256` 是接入前的静态快照，不能验证新增源码。

## 来源与身份

冻结记录见 `../framework-versions-2026-12-11.json` 的 CPUI 条目：官方仓库 `DEEIX-AI/cpui`，稳定版 `0.2.1`，标签 `v0.2.1`，固定提交 `4715737c9184addf1b7f8532bb0166b3d21c8ff3`。本次没有使用浮动分支。

```text
官方完整归档：
https://codeload.github.com/DEEIX-AI/cpui/zip/4715737c9184addf1b7f8532bb0166b3d21c8ff3
官方提交：
https://github.com/DEEIX-AI/cpui/tree/4715737c9184addf1b7f8532bb0166b3d21c8ff3

本地归档：target/reference/latest-2026-12-11/cpui-source/cpui-4715737c9184addf1b7f8532bb0166b3d21c8ff3.zip
字节：3,207,117
SHA256：11e4f61685e19193a85016f39b9c6a73e646e8c8d25b7468e9e6e055b0a4bb29

已下载发行 crate：target/reference/latest-2026-12-11/perf-frameworks/cpui/cpui-0.2.1.crate
字节：761,174
SHA256：8906bd40fc202b82df1ed091e162119f7b626ba10870745a494b2be983e3961d
其 .cargo_vcs_info.json 的 git.sha1 等于上述提交；path_in_vcs 为 crates/cpui。
```

ZIP 内全部 **451 文件**、**330 Rust 文件**、**7,239,635 源码字节**均纳入 `source-manifest.sha256`，包括测试、工具、示例、文档、图标资源、锁文件及隐藏文件；路径相对归档根目录。每行 SHA256 对应原始文件字节。归档有六个 LICENSE/NOTICE 符号链接，记录其链接目标文本原始字节；本地检查副本将这些文本写成普通文件，不创建链接。没有执行上游代码、构建脚本或二进制。

完整检查副本位于 `target/reference/latest-2026-12-11/cpui-source/cpui-4715737c9184addf1b7f8532bb0166b3d21c8ff3/`。根 `Cargo.toml` 的 workspace 版本为 `0.2.1`、edition 为 `2024`、rust-version 为 `1.89`；成员 glob `crates/*`、`tools/*` 共匹配八个 Cargo package：`cpui-icons`、`cpui-notify`、`cpui-render`、`cpui`、`cpui-bench`、`cpui-mobile-gallery`、`cpui-site-live`、`cpui-snapshots`。

## 清单含义与边界

`public-api-candidates.tsv` 是 **9,000 行、328 个源文件/清单文件**的词法审查候选，列为 `path / sha256 / line / kind / name / visibility / snippet`。它包含 2,006 个明确 `public` 候选、1,965 个 `restricted` 候选、19 个 `implicit-public-trait` 候选、5,010 个 `review` 候选。限制可见项、私有和测试宏调用也保留以追踪生成来源。**这些数量不是公共 API 数量，也不是全功能验收分母。**

扫描复用 `scripts/audit-gpui.py` 的 Rust 词法遮罩与候选提取，屏蔽字符串及嵌套注释后记录公开/限制可见声明、公开 trait 隐式项、属性、生成来源和宏定义；本脚本另记录圆括号、花括号、方括号宏调用。候选含 11 个宏定义、4,446 个宏调用来源、41 个生成来源、504 个属性来源、八个 Cargo feature 项，分类详情见 `inventory.json`。属性行号和源文件 SHA 允许后续回溯 cfg/derive/生成位置。

尚未解析模块可达性、重导出的真实可见性、impl 所属类型、宏展开、过程宏生成、依赖重导出、编译条件或各 feature/target 的可用性。跨行声明只记录命中行；词法方法可能重复列出同一语义能力或遗漏未展开能力。后续必须从完整 manifest 逐模块核验、展开宏/重导出，再建立行为级验收分母。

功能与平台边界需继续检查：

| 来源 | 固定版本中的边界 | 当前验证 |
|---|---|---|
| `crates/cpui/Cargo.toml:35` | `default=[]`；`png=[]` 是兼容开关，PNG 始终内建；JPEG、WebP、无空格语言 word-break、Fluent i18n 各有 feature | 静态记录，未构建任何组合 |
| `crates/cpui/src/lib.rs:122`、`:185` | `i18n` 模块及 `t!` 宏需 `i18n` feature | 属性、宏定义及调用已保留，未展开 |
| `crates/cpui-icons/Cargo.toml` | `default=["std"]`，`std=[]` | 静态记录，未验证 no-std |
| `crates/cpui/src/platform/` | Win32/DirectManipulation、Apple、Linux X11/Wayland/portal、Android JNI、浏览器实现有不同 cfg | 仅源码身份，不等于平台实测 |
| `crates/cpui-render/src/present/` | Apple IOSurface、softbuffer、Wayland、layered Windows、Android、Web 呈现与内存回收路径 | 全部文件纳入清单，尚未逐平台验收 |
| `crates/cpui-notify/src/platform/` | Windows、Apple、Linux、unsupported 通知分支 | 全部文件纳入清单，尚未实测 |
| 根 `Cargo.toml:22` | 文本实现使用 harfrust 0.16.2、skrifa 0.50、zeno 0.3.3 | 旧 REA swash 结论不能直接沿用 |

各 package 的原始 feature 映射与 target dependency tables 已记录在 `inventory.json`；源文件上的 cfg 属性与宏生成来源必须另行检查，依赖表不能替代它们。当前测试范围为 Windows；macOS/Linux 开发支持和后续各系统测试要求持续有效。不能将未测平台自动排除，也不能将静态存在判为通过。

## REA 与 Apex 对照

`docs/ui-docs/REA-ATLAS.md` §11 快照为 CPUI 0.1.x/0.1.2，仅已读 29 个文件；旧性能数据和旧路径行号不是本冻结版证据。`docs/ui-docs/apex/COVERAGE-CPUI.md` 于 2026-12-09 报 131 个通过、五个排除，仍有 contract/数据结构级证据；其 `cpui.render.damage-history-age` 引用 `DamageTracker::merge_older` 并未证明真实软件呈现调用链。该台账不能证明本版完整覆盖。

本次确认的三个具体缺口与实施/验收路线见 `gaps.md`：软件呈现多缓冲损伤追补、Fluent 国际化、触摸文本选区手柄与菜单。它们是已确认缺口子集，不能解释为只剩三项。对应 Apex 文件字节身份见 `apex-reviewed-source.sha256`；后续实现改动后需重新核验。

## 可复跑检查

从仓库根运行，Python 3.11+，无新增依赖：

```powershell
# 校验归档身份、路径安全、自检断言及三个已保存清单；不会写文件。
python scripts/audit-cpui.py target/reference/latest-2026-12-11/cpui-source/cpui-4715737c9184addf1b7f8532bb0166b3d21c8ff3.zip

# 如需重建清单并安全提取检查副本；拒绝覆盖内容不一致的既存源码文件。
python scripts/audit-cpui.py target/reference/latest-2026-12-11/cpui-source/cpui-4715737c9184addf1b7f8532bb0166b3d21c8ff3.zip --write --extract
```

脚本固定版本、归档字节数和 SHA256，校验绝对/穿越路径、Windows 保留名、大小界限、大小写碰撞、条目类型及输出目录。断言覆盖安全/不安全路径、宏调用括号形式和已有词法扫描自检。提取不跟随归档链接；逐文件检查副本与 manifest 的路径集合、字节数和 SHA256 已独立校验。结果见 `verification.json`。以上属于清点工具验证，没有执行 Apex 功能测试或性能测试。

```text
source-manifest.sha256 SHA256 = 7276062c9141971bf2fb84d35513df3728640c5b0650eff2b322ee2fdb4d9e97
public-api-candidates.tsv SHA256 = 6c1b4dd040b6c4147ec107902bffce13a0c41ed5197aff7ae27c6c152cf58065
scripts/audit-cpui.py SHA256 = 7443b6bfdb037ed3467866e555a5b125eab58172e83e506cfd7c0a5e46333cbc
```

清单哈希对应本次保存的原始字节，`.gitattributes` 为清单及两个 JSON 禁用换行转换。脚本哈希为本次 Windows 工作树字节身份；词法扫描器自身哈希也保存于 `inventory.json`。

[Fluent 翻译核心](fluent-core/README.md)随后接入真实 FTL、语言协商、消息/词项/属性、数值复数、源语言回退、诊断和共享资源替换；15 项聚焦测试及 Clippy 通过。原生弱订阅、ViewHost 更新和多窗口联动仍待实现；不改写本目录接入前的源码定位快照。

复检结果：九框架和全部组件生态尚未完整核验，已知缺口尚未实现，性能与帧率尚未在这一冻结范围证明；完整达标连续次数 **0/3**，继续执行未完成任务。
