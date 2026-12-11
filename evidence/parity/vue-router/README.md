# Vue Router 5.6.1：相对路径、URL 片段与内存历史差分

2026-12-11，参考 `docs/ui-docs/REA-ATLAS.md` §49。Node 24.18.0 运行官方 `vue-router@5.6.1` / `vue@3.5.34`，生产 CJS 入口、`createMemoryHistory()`；参考匹配用 `strict: true`，显式声明 `/docs` 和 `/docs/`，不把默认非严格匹配算作通过。已校验路由器 tarball 的 npm `dist.integrity`：

```text
sha512-CgcxR/XBuqaDKwu0QnSEzosjPq7hbLXVhov5SD8CHmnh6NYjJRHuWFOfJhZvB6XCc7NGYl6sttHRxai+VUJ30g==
```

[同一份 40 步输入](fragment-steps.tsv)驱动参考与 Apex `RouterV2`；[参考结果](vue-router-fragments.tsv)记录操作、重复导航判定、`path`、`fullPath`、`hash`、`q` 及匹配记录数。覆盖绝对路径、仅片段或仅查询的导航、片段内的 `?` 和多重 `#`、`+` 不转为空格、Unicode 与无效 UTF-8、缺失和空片段的区别、不同原始拼写解码后判定重复、显式带查询和片段的重定向目标、历史前进后退。新增 18 步覆盖相对于当前路由目录的同级/上级导航、`.` 与 `..` 尾斜杠、根目录截断、保留非前导点段及由历史恢复相对结果。另有 Apex 原生断言覆盖相对初始路径、链接状态、守卫接收的路径和相对守卫重定向。修复前，`section?q=b#link` 无法匹配 `/docs/section`。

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

**仅本组内存路由行为通过。** 尚未覆盖默认非严格匹配、记录重定向继承查询及片段、Vue 查询参数的空值与排序、锚点滚动、别名、命名与可选/重复参数的完整行为、Web/Hash history、Vue 组件和工具链；未引入 JS 运行时依赖。
