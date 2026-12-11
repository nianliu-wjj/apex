# Vue Router 5.6.1：URL 片段与内存历史差分

2026-12-11，参考 `docs/ui-docs/REA-ATLAS.md` §49。Node 24.18.0 运行官方 `vue-router@5.6.1` / `vue@3.5.34`，生产 CJS 入口、`createMemoryHistory()`。已校验路由器 tarball 的 npm `dist.integrity`：

```text
sha512-CgcxR/XBuqaDKwu0QnSEzosjPq7hbLXVhov5SD8CHmnh6NYjJRHuWFOfJhZvB6XCc7NGYl6sttHRxai+VUJ30g==
```

[同一份 22 步输入](fragment-steps.tsv)驱动参考与 Apex `RouterV2`；[参考结果](vue-router-fragments.tsv)记录操作、重复导航判定、`path`、`fullPath`、`hash`、`q` 及匹配记录数。覆盖绝对路径、仅片段或仅查询的导航、片段内的 `?` 和多重 `#`、`+` 不转为空格、Unicode 与无效 UTF-8、缺失和空片段的区别、不同原始拼写解码后判定重复、显式带查询和片段的重定向目标、历史前进后退。另有 Apex 原生断言覆盖构造后的快照、链接状态与守卫的位置参数。

```powershell
$p = (New-Item -ItemType Directory -Force target/reference/vue-router-5.6.1-rerun).FullName
npm pack --ignore-scripts --pack-destination $p vue-router@5.6.1
$pkg = Join-Path $p 'vue-router-5.6.1.tgz'
$hex = (Get-FileHash -Algorithm SHA512 -LiteralPath $pkg).Hash
$actual = 'sha512-' + [Convert]::ToBase64String([Convert]::FromHexString($hex))
if ($actual -cne 'sha512-CgcxR/XBuqaDKwu0QnSEzosjPq7hbLXVhov5SD8CHmnh6NYjJRHuWFOfJhZvB6XCc7NGYl6sttHRxai+VUJ30g==') { throw 'Vue Router archive integrity mismatch' }
npm install --ignore-scripts --no-audit --no-fund --legacy-peer-deps --prefix $p --save-exact $pkg vue@3.5.34
$env:NODE_ENV = 'production'
node evidence/parity/vue-router/probe-fragments.mjs "$p/node_modules/vue-router" > "$p/vue-router-fragments.tsv"
git diff --no-index --ignore-cr-at-eol evidence/parity/vue-router/vue-router-fragments.tsv "$p/vue-router-fragments.tsv"
cargo test --locked -p apex-app --all-features --test vue_router_fragments
```

**仅本组内存路由行为通过。** 尚未覆盖带路径段的相对导航、记录重定向继承查询及片段、Vue 查询参数的空值与排序、锚点滚动、别名、命名与可选/重复参数的完整行为、Web/Hash history、Vue 组件和工具链；未引入 JS 运行时依赖。
