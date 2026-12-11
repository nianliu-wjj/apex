# 组件与生态参考版本冻结（2026-12-11）

[机器可读身份清单](ecosystem-versions-2026-12-11.json)记录官方发布时间、完整提交、
npm tarball 的 SHA-512/SHA-256、官方元数据来源及本地原始记录的摘要。
本组只冻结参考身份，**不证明 Apex 全功能覆盖或性能达标**。

截至 Asia/Shanghai 的 2026-12-11，按官方 npm 完整 `versions/time` 排除预发行，
选发布时间不晚于该日的最大稳定语义版本；八个主包均与观测时的官方 `latest` 标签一致。
发布包已下载，9 个 tarball（含 shadcn registry）全部通过 `dist.integrity` 校验，
且归档内 `package/package.json` 的名称与版本相符。没有执行上游安装脚本。

| 参考 | 稳定版本 / 批准快照 | 官方发布时间（UTC） | 对应源码提交 |
| --- | --- | --- | --- |
| Element Plus | 2.14.9 | 2026-11-27 14:37:42.368 | `ebb4e4e2e12be6dc75c6c5d1b6865df94310b743` |
| Naive UI | 2.45.3 | 2026-08-27 20:02:50.366 | `42a52e6436b38bed456fee19eb0b89cdcd00fcc2` |
| shadcn/ui | `shadcn@4.24.1` 仓库快照；registry 0.3.1 | CLI npm：2026-12-04 12:09:55.709；GitHub release：12:07:21 | `a3ba5d44947e53034ac124f728e20b3b5b20e53f` |
| Pinia | 4.1.0 | 2026-10-14 09:23:41.844 | `270a217851eae9f4b2d7fc3e3b05d98024348269` |
| mitt | 3.0.1 | 2023-07-04 17:31:47.638 | `b240473b5707857ba2c6a8e6d707c28d1e39da49` |
| Vue Router | 5.7.0 | 2026-12-10 15:37:46.500 | `778d4ebb231d8c2e0da862c697c829255b7c8113` |
| Less | 4.9.1 | 2026-09-02 20:05:22.804 | `1df9072ee9ebdadc791bf35dfb1dbc3ef9f1948f` |
| Anime.js | 5.0.1 | 2026-12-08 16:38:53.919 | `bfe397900d3a6309f39c82213e82b86d54a9b0bb` |
| Galaxy | 用户批准当前公开快照，无稳定 release/tag | 提交：2024-09-02 14:32:05 | `adbd2adde0a299a3956ea288fb444ec01891ca41` |

Naive UI、Pinia、Router 和 shadcn 发布包的 npm 元数据没有 `gitHead`，
表中提交来自官方仓库对应 tag 的解引用；清单保留标签对象与证据来源，
没有把 `target_commitish=main` 当作发布提交。其余四个提交来自官方 npm `gitHead`。
源提交身份与发行包身份分别保存，后续源码清点仍须核对实际源码文件。

shadcn 的 CLI 与 `@shadcn/registry` 是两个发行包，两个正式 tag 指向同一个上述提交。
组件、registry 变体和样例应从该仓库快照逐项验收，不能把 CLI 版本或 CLI 包校验
折算为组件验收；未使用浮动 `main` 作为稳定版本。

Galaxy 官方 releases API 返回空列表，Git 没有 tags；截至日期的最后提交与当前 HEAD
均为上表快照。用户已于 2026-12-11 明确批准它作为完整验收基线，
范围仍为 **3,802 个独立样例及全部互不相同的视觉/交互能力**，没有排除功能。
其目录与原 ZIP 身份沿用 [Galaxy 逐样例台账](galaxy/README.md)。

已有证据需按新基线复核：Router 5.6.1 和 Anime.js 5.0.0 不是本次最新稳定版；
mitt 的旧 `6b41670…` 位于 3.0.1 标签之后，不能直接充当 3.0.1 的冻结证据。
Pinia/Less 版本保持一致，也仍须逐项补足全量功能与原生行为验证。

复跑发行包完整性检查（从仓库根目录，PowerShell）：

```powershell
$lock = Get-Content -Raw evidence/parity/ecosystem-versions-2026-12-11.json | ConvertFrom-Json
$destination = (New-Item -ItemType Directory -Force target/reference/ecosystem-frozen-rerun).FullName
foreach ($project in $lock.projects | Where-Object npm_package) {
    $packed = npm pack --ignore-scripts --json --pack-destination $destination "$($project.npm_package)@$($project.stable_version)" | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'npm pack failed' }
    $archive = Join-Path $destination $packed[0].filename
    $hex = (Get-FileHash -LiteralPath $archive -Algorithm SHA512).Hash
    $integrity = 'sha512-' + [Convert]::ToBase64String([Convert]::FromHexString($hex))
    if ($integrity -cne $project.npm_integrity) { throw "integrity mismatch: $($project.npm_package)" }
    if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -cne $project.artifact.sha256) { throw 'SHA-256 mismatch' }
}
```

官方 npm 与 GitHub 元数据以及 Git refs 原文保存在
`target/reference/latest-2026-12-11/ecosystem/`；可依据 JSON 中的来源重新查询。
元数据目录受 `target` 忽略规则保护，不进入发行包；重新查询得到的全量 metadata
可能随未来发布变化，按固定截止日期重选后须核对发行版本和不可变归档摘要。
本组未修改运行时代码，未测试 Apex 组件或 macOS/Linux。
