# GPUI 0.3.0 全仓源码身份与公共 API 候选

冻结日期为 **2026-12-11**，版本选择见 [九框架版本冻结](../framework-versions-2026-12-11.md) 和 [机器可读记录](../framework-versions-2026-12-11.json)。本目录记录官方仓库的完整源码身份，供后续逐项建立 Apex 实现与行为证据；**公共 API 候选不代表已经完成验收，也不能作为全部功能的最终分母**。

| 项目 | 冻结值 |
| --- | --- |
| 官方仓库 | `zed-industries/gpui` |
| 稳定版本 / Git tag | `0.3.0` / `v0.3.0` |
| 仓库提交 / 发布 crate 的 VCS 提交 | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| 官方 ZIP | `https://codeload.github.com/zed-industries/gpui/zip/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| ZIP 字节数 | `7,708,995` |
| ZIP SHA-256 | `84dca92367c7bef061bcacbadde4f0488afc51e1fa1b39ea5dd7990b8da1c192` |
| 完整仓库文件数 / Rust 文件数 | `533` / `307` |
| 全部文件原始字节之和 | `15,282,309` |
| ZIP 内符号链接条目 | `22`，哈希对象为链接目标文本，不解引用 |
| 文件清单 SHA-256 | `a50eefdfafdd7acac51d7ce5a2a66ca3daac474a142cf3d31fb4dc5d33009a88` |
| 候选 TSV SHA-256 | `23b78a0cf060a0dd217a21c3cdf7ecb5d5930283e0b46cf553f2c8005b6710c5` |

[source-manifest.sha256](source-manifest.sha256) 为全部 533 个非目录条目逐一记录 `SHA-256␠␠相对路径`，按路径排序；Rust、其他源码、宏、Cargo 配置、平台资产、文档、示例、测试、网站和许可证均保留，未用 REA Atlas 的子集替代完整仓库。目录条目不计为文件。符号链接与其他条目均按 ZIP 内原始数据取哈希，22 个链接均为 README 或许可证链接。

局部 [.gitattributes](.gitattributes) 保留文件清单、候选表和原生测试产物的原始字节，避免不同系统的 Git 换行转换改变所记录的产物哈希。

根 `Cargo.toml` 的全部 19 个 workspace member 已纳入源码身份：`bench_metrics`、`gpui`、`gpui_macros`、`gpui_platform`、`gpui_platform_apple`、`gpui_platform_ios`、`gpui_platform_linux`、`gpui_platform_macos`、`gpui_platform_web`、`gpui_platform_windows`、`gpui_renderer_d3d11`、`gpui_renderer_wgpu`、`gpui_scheduler`、`gpui_shared_string`、`gpui_util`、`http_client`、`refineable`、`refineable/derive_refineable`、`sum_tree`。复跑脚本核对根清单成员数量，不因平台暂未实测而删除源码。

## 候选表的含义与边界

[public-api-candidates.tsv](public-api-candidates.tsv) 有 `8,098` 条词法候选，涉及 `314` 个源码或 Cargo 清单文件。列为 `path`、`source_sha256`、`line`、`kind`、`name`、`visibility`、`source`。`line` 与简短源码片段用于导航，完整文件的身份由同一行哈希和文件清单验证。

| 候选类别 | 条数 |
| --- | ---: |
| 明示 `pub` 声明、字段和重导出，`visibility=public` | 4,546 |
| `pub(crate)` 等受限可见声明，`visibility=restricted` | 1,456 |
| 公共 trait 中隐式公开的函数与关联类型 | 636 |
| 宏、生成入口、条件属性与 Cargo feature 来源，`visibility=review` | 1,460 |

脚本在全部 `.rs` 文件中屏蔽注释及字符串后搜集声明，不编译 Rust，也不执行上游 `build.rs`、宏、脚本或示例。保留受限声明与生成入口，便于从公共出口向实现追踪。这是词法扫描：公共模块的可达性、重导出中的所有名称、trait 实现、宏展开、元组字段、条件编译后的实际签名等仍须逐项检查；候选可能包含不可从 crate 根访问的内部 `pub` 或测试、示例项。

尤其必须继续核对：

- `gpui_macros` 与 `derive_refineable` 的展开、样式辅助方法及 action/context/render 宏；仅列出生成入口不等于列出全部生成 API。
- 每个 crate 的 Cargo feature、`cfg` / `cfg_attr`、构建脚本和目标依赖。条件属性候选的片段可能只含多行属性的首行，完整条件须回到冻结源文件读取。
- Windows、macOS、Linux、iOS、Web 的平台实现，以及 D3D11 / wgpu 渲染器与运行时行为；当前授权仅 Windows 实测，其他系统保留开发支持并等待后续实测。
- 与 Apex 的功能映射、正反例、原生交互、性能和帧率证据。源码文件身份与符号数量不能证明功能或性能达标，连续完整复检仍为 **0/3**。

## 在 Windows 上复跑

先把上述官方 ZIP 放到以下位置；下载失败、归档大小或哈希不同均应停止并核查，不替换固定身份。

```powershell
python scripts/audit-gpui.py target/reference/latest-2026-12-11/gpui-source/gpui-531fd5df2f7fb9c6f8406f885c5254dfa5755ba9.zip
```

默认模式核对归档的大小与 SHA-256、完整文件数量及版本、每个 ZIP 路径和文件哈希，再重新计算并逐字节核对两份清单。内置 assert 自检覆盖注释/字符串排除、嵌套注释、公共 trait 成员及受限声明，并拒绝路径穿越、绝对路径、Windows 保留名和不安全字符。ZIP 中的重复路径、大小写冲突、非普通文件/目录/符号链接类型及超出大小限制的条目会被拒绝。

需要重建清单或读取本地源码时，使用明确的生成模式：

```powershell
python scripts/audit-gpui.py target/reference/latest-2026-12-11/gpui-source/gpui-531fd5df2f7fb9c6f8406f885c5254dfa5755ba9.zip --write --extract
```

输出固定在本目录和 `target/reference/latest-2026-12-11/gpui-source/gpui-531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/`，写入前验证绝对路径在目标目录内。源码解包将链接目标文本写为普通文件，不创建或跟随上游符号链接；已存在且内容不同的源码文件不会被覆盖。这里的源码用于静态检查，其链接形式不用于上游构建。首轮生成与优化后默认复跑均通过，未编译或执行上游代码。

## 已确认的 Apex 缺口线索

以下记录初次清点时确认的能力缺口；没有通过旧版本源码比较证明它们都由 0.3.0 新增。之后完成的图像剪贴板读写与 Windows 原生验证见 [剪贴板证据](clipboard-windows-2026-12-11/README.md)，其余缺口仍待实现与验收。

| 线索 | GPUI 冻结源码位置 | Apex 当前状态 |
| --- | --- | --- |
| 剪贴板图像、字符串元数据、多条目与文件写入 | `crates/gpui/src/platform.rs:3332` 的 `ClipboardItem`、`:3373` 的 `ClipboardEntry`，及其构造/读取方法 | 初次清点仅有文本读写、HTML 写入和文件路径读取；图像读写已补齐并通过本轮 Windows 验证，文件写入、元数据、多条目仍缺失 |
| 屏幕捕获源和流 | `crates/gpui/src/platform.rs:440` 的能力查询/源枚举及 `:797`、`:811` 的源/流 trait | 在 Apex `crates` 的生产 Rust 源码中未找到对应公共捕获能力 |
| 系统凭据存储 | `crates/gpui/src/platform.rs:655` 的 `write_credentials`、`:672` 的 `read_credentials`、`:673` 的 `delete_credentials` | 在 Apex `crates` 的生产 Rust 源码中未找到对应凭据服务 |
| 温度、电源模式和阻止空闲休眠 | `crates/gpui/src/platform.rs:553` 起的相关 Platform 方法及状态类型 | 在 Apex `crates` 的生产 Rust 源码中未找到对应状态或系统服务 |

这些线索应进入待实现/待验收台账，不能给本目录记为功能完成。
