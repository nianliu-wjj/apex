# 九框架：截至 2026-12-11 的稳定版本与源码身份

用户确认的九个框架全部保留。机器数据以
[`framework-versions-2026-12-11.json`](framework-versions-2026-12-11.json) 为准。
本组完成**版本与提交身份核对**，不证明 Apex 覆盖这些框架的全部功能；
完整源码文件/API 清点仍待执行，全面复检通过仍为 **0/3**。

稳定版本必须在 `2026-12-11T23:59:59+08:00` 前发布，无 draft/prerelease 标记，
且版本号不含 SemVer 预发行后缀。`main`、`HEAD`、nightly 和 beta 不替代稳定版本。
核对使用官方 GitHub 发布记录、完整 Git 标签，以及适用的 crates.io 发布元数据；
原有 REA 文档的版本只作历史参照。

| 项目 | 稳定版本 / Git 标签 | 官方发布时间（UTC） | 完整标签提交 |
| --- | --- | --- | --- |
| GPUI | 0.3.0 / `v0.3.0` | 2026-12-09 17:39:16.257735（crate） | `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` |
| CPUI | 0.2.1 / `v0.2.1` | 2026-12-10 06:46:28（GitHub） | `4715737c9184addf1b7f8532bb0166b3d21c8ff3` |
| Floem | 0.2.0 / `v0.2.0` | 2024-11-15 00:27:10（GitHub） | `574638db95a4cf898f6156fa1db375de7a1d49c3` |
| Fluent-Qt | 1.13.2 / `v1.13.2` | 2026-12-08 13:00:11（GitHub） | `33ab5725a2dfbf78f75971d55b6495f8491afd5c` |
| NSH | 0.9.0 / `v0.9.0` | 2026-12-09 05:36:51（GitHub） | `24aaed6cad66d4456cbaae5145694dd9c1aafae0` |
| MyGo | 0.11.1 / `v0.11.1` | 2026-12-02 03:30:38（GitHub） | `a6b1443931c10e6308c5fec726ec9544ee54bba5` |
| Viva | 0.6.12 / `v0.6.12` | 2026-12-04 15:38:32（GitHub） | `92ab4d138411f2c306450e58c820b96bfad12473` |
| egui | 0.38.0 / `0.38.0` | 2026-12-01 16:52:42（GitHub） | `41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e` |
| Jalium.UI | 26.11.2 / `v26.11.2` | 2026-12-08 13:21:37（GitHub） | `73d582762a99e6eec320739b0c79d530aeab16ff` |

MyGo 的官方 `releases/latest` 返回 `v1.0.0-beta.11`，并设置 `prerelease=false`；
HTML 也把它标为 Latest。由于版本名明确含 beta，仍按稳定版要求排除。
完整标签及 100 条发布记录共同选出 `v0.11.1`；JSON 保留了官方 latest 的原始关键字段。
NSH 的 2026-12-10 nightly 明确标为 prerelease，同样排除。

GPUI 的 GitHub latest API 本次返回 404；不据此猜测 GitHub 发布状态。
官方 crates.io 的最高非撤回正式版本为 0.3.0，完整 Git 标签、发布 crate 的
`.cargo_vcs_info.json` 与 SHA-256 相符，因而冻结该稳定库身份。
Floem 的最新正式发布仍是 0.2.0，不能用较新的主分支提交替代。

GPUI、CPUI、Floem、egui 四份发布 crate 已下载，SHA-256 均与 registry checksum 相同。
前面三项的 crate VCS 与标签提交一致；egui 的 crate VCS 是
`21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67`，与标签提交不同。
JSON 分别保存标签和 crate 身份。后续全框架范围按标签清点，发布库行为按 crate 验证；
这两份 egui 源码尚未作逐文件/行为差分，不假定等价。

JSON 每个 `sources` 项包含官方 URL、原始观测文件位置、字节数和 SHA-256；
`selected_release` 保留版本、draft/prerelease、发布时间与发布 ID。
原始下载位于 `target/reference/latest-2026-12-11/`，是本机观测缓存。
本组自检确认九项唯一、正式版本、完整提交、截止日期、正确解引用标签，
并校验上述四个 crate。2026-12-11 07:47:34 UTC 再次在线查询全部九个标签，
完整提交均相符；原始命令/返回值已嵌入 JSON 的 `live_tag_reverification`。
未修改生产代码或运行 UI/性能测试。

从仓库根目录反查完整标签（带注释标签使用解引用后的提交）：

```powershell
$manifest = Get-Content -Raw -LiteralPath evidence/parity/framework-versions-2026-12-11.json | ConvertFrom-Json
if ($manifest.frameworks.Count -ne 9) { throw 'Expected nine frameworks' }
foreach ($framework in $manifest.frameworks) {
    $tag = 'refs/tags/' + $framework.tag
    $found = @(git ls-remote --tags ($framework.repository + '.git') $tag ($tag + '^{}'))
    if ($LASTEXITCODE -ne 0 -or $found.Count -eq 0) { throw ('Missing tag: ' + $framework.id) }
    $peeled = $found | Where-Object { $_.EndsWith('^{}') } | Select-Object -First 1
    $reference = if ($peeled) { $peeled } else { $found[0] }
    if (($reference -split '\s+')[0] -cne $framework.source_commit) {
        throw ('Tag changed: ' + $framework.id)
    }
}
```

重新核查「截至日期的最新稳定版」需读取 JSON 中官方版本/发布列表 URL，
按上述日期及稳定规则过滤后选最高正式版本；不要只读取 GitHub latest。
下载量等元数据会变化，原始响应 SHA-256 记录本次观测，不要求以后动态响应逐字节相同。
完整仓库源码包、文件清单、公开组件/变体/状态、运行行为和 Windows 原生性能均待补验。
