# Vue Router：5.6.1 既有差分与 5.7.0 动态路由

2026-12-11，参考 `docs/ui-docs/REA-ATLAS.md` §49。Node 24.18.0 运行官方 `vue-router@5.6.1` / `vue@3.5.34`，生产 CJS 入口、`createMemoryHistory()`；路径/记录组使用严格匹配；另用独立匹配选项组验收已覆盖的非严格与大小写行为。已校验路由器 tarball 的 npm `dist.integrity`：

```text
sha512-CgcxR/XBuqaDKwu0QnSEzosjPq7hbLXVhov5SD8CHmnh6NYjJRHuWFOfJhZvB6XCc7NGYl6sttHRxai+VUJ30g==
```

[同一份 63 步输入](fragment-steps.tsv)驱动参考与 Apex `RouterV2`；[参考结果](vue-router-fragments.tsv)记录操作、重复导航判定、`path`、`fullPath`、`hash`、`q` 及匹配记录数。覆盖绝对路径、仅片段或仅查询的导航、片段内的 `?` 和多重 `#`、`+` 不转为空格、Unicode 与无效 UTF-8、缺失和空片段的区别、不同原始拼写解码后判定重复、显式带查询和片段的重定向目标、历史前进后退。新增 18 步覆盖相对于当前路由目录的同级/上级导航、`.` 与 `..` 尾斜杠、根目录截断、保留非前导点段及由历史恢复相对结果。另有 Apex 原生断言覆盖相对初始路径、链接状态、守卫接收的路径和相对守卫重定向。修复前，`section?q=b#link` 无法匹配 `/docs/section`。

记录重定向组新增 23 步。仅指定路径的记录重定向继承查询和片段；目标指定 `?` 或 `#` 时按目标重建两者。覆盖仅片段的相对目标、相对路径以当前已提交地址为基准、多跳和历史；也比较重复参数、裸键与空串、空格与字面加号、整数键顺序、无效编码及重定向后重复导航。旧产物在首个仅路径记录重定向用例丢失查询与片段；修复后通过。

Apex 的 `Query::get` / `get_all` 保持原有字符串接口（裸键仍读作空字符串）；可用 `push_valueless` 和 `is_valueless` 写入及区分裸键。`Query::encode` 改为保留非整数键的首次出现顺序、用 `+` 表示空格并保留裸键；普通字符串导航仍保留原始 URL 拼写。Rust 映射将键名作为普通数据，不引入 JavaScript 对象原型语义。

[记录身份探针](probe-record-identity.mjs)与 Apex 以严格且区分大小写的记录匹配，执行同一份 [59 步输入](record-steps.tsv)并比对[输出](vue-router-record-identity.tsv)。判重比较原始记录身份、已解码参数、规范化查询与片段，而非路径字符串。覆盖主路径和别名、嵌套路由的绝对别名、不同记录不合并、`+` 与 `%2B`、编码斜杠只解码一次、Unicode、非法 UTF-8 原样保留、不同查询或片段仍导航，以及重复导航不写入历史。旧 Apex 首步将 `%7e` 直接作为参数，下一步也不会识别等价别名；原有 32 步参考结果保持不变。Apex 另测守卫不因重复导航运行、约束在解码前匹配、加载器和路由属性接收解码后的参数。`PathPattern` 自身继续返回原始匹配片段。

嵌套别名增加了 27 步对照。相对子路径和相对子别名接入实际父路径（含父别名），绝对子路径不重写但保留祖先链；空子路径与父路径同分时由子记录匹配。覆盖三层嵌套、带连续尾斜杠的父别名、绝对子路径同分排序、别名判重和历史恢复。修改前首个新增用例 `/groups/a/work/1` 返回 `MatcherNotFound`；修改后 59 步均通过。Apex 另测直接以别名初始化时的规范记录链、元数据合并和解码参数投影。

[路径匹配选项探针](probe-matching.mjs)对照 [82 步输入](matching-steps.tsv)与[参考输出](vue-router-matching.tsv)。`RouterV2::with_match_options` 接受 `RouteMatchOptions`：默认不严格且不区分大小写，既用于初始路由也用于后续导航。对照覆盖单个尾斜杠、根路径和连续斜杠、别名、嵌套、静态与动态优先级、支持的参数约束、部分 Unicode 以及不重写 URL 和解码后的参数。`RouterV2::new` 仍选择严格且区分大小写；连续前导斜杠不再被折叠。大小写不敏感只作用于匹配，不把不同大小写的参数判为重复。

匹配选项遵循仓库的私有结构体字段约束：用 `with_strict`/`with_sensitive` 配置，
用 `is_strict`/`is_sensitive` 只读查询；既有匹配差分已迁移到 builder API。

记录级 `with_strict`、`with_sensitive` 接受 `true` 与 `false`，覆盖各自的路由器默认值，别名随记录生效；子记录使用路由器默认值，除非子记录自己覆盖。新增 36 步冻结对照：保留原模式的尾斜杠、显式 `false`、子记录与别名、参数约束的大小写及同形静态记录的优先级。

[链接探针](probe-links.mjs)用冻结包的实际 `RouterLink` 服务端渲染 `<a>`，从 class 和 `aria-current` 取数，对照 [44 个输入](link-steps.tsv)及[输出](vue-router-links.tsv)。`RouterV2::link_state` 以规范记录身份和已解码参数判断祖先激活/精确激活，而非 URL 前缀；仅精确激活返回 `aria-current="page"`。覆盖主路径与别名等价、默认子路由回退、绝对嵌套、仅 URL 前缀相同的独立记录、编码参数、大小写、相对链接、未知记录、查询/片段不影响活动状态、以及不跟随重定向。修改前首个主路径对别名用例不激活，修改后 44 个用例均一致。Apex 另测前进/后退、无守卫或加载器副作用，以及 Meta/Ctrl 点击绕行。独立 `RouteLinkState::resolve` 仍按路径求活动状态，但祖先不再被标为当前页。

Windows 上使用 Node 24.18.0 重新运行四组探针，63 / 59 / 82 / 44 行与收录结果一致；`apex-app` 全功能 `--lib --tests` 共 63 项通过，链接与 Shell 扩展目标 Clippy 无警告。

路径模板、优先级与嵌套别名现在在路由器创建时编译一次；查询共用已分段的输入，先尝试排好序的模板。规范记录用父索引保存链，继续保留同分声明顺序、默认子记录优先、别名判重、参数解码和原有 `PathPattern::match_path` 返回分数。新增两个常规回归覆盖 96 组路由的首/中/末组身份与历史，以及根路径、连续斜杠和空尾通配符的公开分数与原始捕获。

Windows、Rust 1.96.1、工作区 dev 优化配置下，用 385 个规范记录展开的 1,729 个模板查询 1,024 个链接，先预热一次、再记录七次；每次断言 512 个活动链接、256 个精确活动链接。优化前使用保留的 `ff37c98` 探针二进制（SHA-256 `c6a130eb61f9954a1c76609455d6cd1dd1353f6a267057436868b918f48bfdf5`）；[前测原始输出](link-timing-before.txt)与[后测原始输出](link-timing-after.txt)均已收录。

| 此次固定输入 | 创建中位数 | 1,024 次查询中位数 | 查询最小–最大 |
| --- | --- | --- | --- |
| 优化前 | 3.3794 ms | 3,019.0895 ms | 777.1320–3,361.0890 ms |
| 预编译后 | 0.8727 ms | 13.9323 ms | 10.9881–15.3332 ms |

前测机器负载波动明显，不据此承诺优化倍数。此组仅测内存路由 CPU 操作，未测原生 GUI 帧率；仍按模板线性查找，且别名组合占用创建时内存。修改后 `apex-app --all-features --lib --tests` 原有 63 项与新增两个回归通过，局部 Clippy 无警告。计时探针有意忽略，手动运行时不施加跨机器时间阈值：

```powershell
cargo test --locked -p apex-app --all-features --test router_link_perf -- --ignored --nocapture
```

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
node evidence/parity/vue-router/probe-record-identity.mjs "$p/node_modules/vue-router" > "$p/vue-router-record-identity.tsv"
git diff --no-index --ignore-cr-at-eol evidence/parity/vue-router/vue-router-record-identity.tsv "$p/vue-router-record-identity.tsv"
node evidence/parity/vue-router/probe-matching.mjs "$p/node_modules/vue-router" > "$p/vue-router-matching.tsv"
git diff --no-index --ignore-cr-at-eol evidence/parity/vue-router/vue-router-matching.tsv "$p/vue-router-matching.tsv"
node evidence/parity/vue-router/probe-links.mjs "$p/node_modules/vue-router" > "$p/vue-router-links.tsv"
git diff --no-index --ignore-cr-at-eol evidence/parity/vue-router/vue-router-links.tsv "$p/vue-router-links.tsv"
cargo test --locked -p apex-app --all-features --test vue_router_fragments --test vue_router_record_identity --test vue_router_matching --test vue_router_links
```

**仅上述固定版本的内存路由行为通过。** 尚未覆盖完整路径语法与优先级、完整 RouterLink API 与原生点击/浏览器验证、自定义查询编解码、对象/函数记录重定向、锚点滚动、命名与可选/重复参数的完整行为、Web/Hash history、Vue 组件和工具链；未引入 JS 运行时依赖。

## 5.7.0 动态路由（截至 2026-12-11 最新稳定版）

官方 npm 于 **2026-12-10T15:37:46.500Z** 发布 `vue-router@5.7.0`。
官方标签 `v5.7.0` 解引用到 `778d4ebb231d8c2e0da862c697c829255b7c8113`；
下载 tarball SHA-512 与官方 `dist.integrity` 一致：

```text
sha512-58FT+B+MIDJN3dKau4ACRms+gDJYm2P6/AZcRJelLdj3CCytMtqOCtUTWFuCMx6gkP4hM60719Z7WN3p0Bfcbw==
```

Node 24.18.0 用生产 CJS 入口与 `createMemoryHistory()` 执行
[46 步输入](dynamic-steps.tsv)、[官方探针](probe-dynamic.mjs)并收录[输出](vue-router-dynamic.tsv)。
Vue 3.5.34 满足此包的官方 peer range；未引入 Apex 运行依赖。
对照包括规范记录与别名枚举、同名新注册移除旧子树、重复或旧注册回调不删除替代记录、
无名记录删除、同一新子树内的同名兄弟覆盖、未知父名字的根注册、默认子路由优先、
动态子记录不复制到既有父别名、当前快照保留、同 URL 替换后重新导航、删除后历史空匹配及清空后重加。
`missing` 行仅检查没有匹配：官方使用 `resolve`，Apex 检查 `MatcherNotFound`；
未用这些行验收未知 URL 导航、导航钩子或失败对象的全部行为。

Apex 为 `add_route` / `add_child_route` 提供绑定路由器身份的 `RouteRegistration`；
`remove_route` / `remove_registration` 删除子树和所有别名，`get_routes` / `has_route` / `clear_routes` 查询或清空。
紧凑存储中的索引可变化，历史和句柄使用不复用的 ID，避免删除或替换后错误激活。
增删不改变导航 generation；历史目标身份未变时复用缓存，保留原有 loader/guard 行为。
额外原生断言检查外来句柄、非法注册无副作用、祖先名字复用拒绝、100 次替换保留身份与表大小、
替代 loader 失败时不移动历史游标，以及无关增删后缓存、scroll 和导航 token 保留。

2026-12-11 Windows 原生实测：`apex-app --all-targets --all-features` 退出 0，
共 74 个测试通过、1 个既有本地计时探针默认忽略；其中动态 5/5 与原有 Vue Router 回归 11/11 通过。
`apex-macros` 的 `workspace_no_pub_fields` 架构门禁 1/1 通过，未放宽门禁。
完整日志位于 `target/reference/vue-router-5.7.0/apex-app-tests.txt` 和
`workspace-no-pub-fields-cargo.txt`。被忽略的计时探针不计为性能或帧率验收通过。
依赖 `apex-runtime` 的两个 lint 经对应实现任务修正后，
`apex-app --all-targets --all-features` 的 Clippy 在 `-D warnings` 下复跑退出 0（13.16 秒），
日志为 `target/reference/vue-router-5.7.0/apex-app-clippy.txt`；最初失败日志另保留为 `apex-app-clippy-initial.txt`。

```powershell
$p = (New-Item -ItemType Directory -Force target/reference/vue-router-5.7.0).FullName
npm pack --ignore-scripts --pack-destination $p vue-router@5.7.0
$pkg = Join-Path $p 'vue-router-5.7.0.tgz'
$hex = (Get-FileHash -Algorithm SHA512 -LiteralPath $pkg).Hash
$actual = 'sha512-' + [Convert]::ToBase64String([Convert]::FromHexString($hex))
if ($actual -cne 'sha512-58FT+B+MIDJN3dKau4ACRms+gDJYm2P6/AZcRJelLdj3CCytMtqOCtUTWFuCMx6gkP4hM60719Z7WN3p0Bfcbw==') { throw 'Vue Router integrity mismatch' }
npm install --ignore-scripts --no-audit --no-fund --legacy-peer-deps --prefix $p --save-exact $pkg vue@3.5.34
$env:NODE_ENV = 'production'
node evidence/parity/vue-router/probe-dynamic.mjs "$p/node_modules/vue-router" > "$p/dynamic.tsv"
git diff --no-index --ignore-cr-at-eol evidence/parity/vue-router/vue-router-dynamic.tsv "$p/dynamic.tsv"
cargo test --locked -j 1 -p apex-app --all-targets --all-features
cargo test --locked -j 1 -p apex-macros --test workspace_no_pub_fields
cargo clippy --locked -j 1 -p apex-app --all-targets --all-features -- -D warnings
```

本组只对照动态注册与内存路由行为。`get_routes` 当前仅枚举路径、名字与别名规范路径，
完整归一化记录 API、响应式 `routesVersion`、浏览器 history、Vue 组件及工具链不计通过。
另将四个原有探针复制到下载目录，仅把版本断言从 `5.6.1` 改为 `5.7.0`，
在生产 CJS 上重跑 fragments、record-identity、matching、links；四组输出均与原固定输出一致。
原探针与原输出保留，最新版本对照可用以下命令复核，不能据此扩展到未列入输入的功能：

```powershell
foreach ($name in @('fragment-steps.tsv', 'record-steps.tsv', 'matching-steps.tsv', 'link-steps.tsv')) {
    Copy-Item -LiteralPath (Join-Path 'evidence/parity/vue-router' $name) -Destination (Join-Path $p $name)
}
foreach ($name in @('fragments', 'record-identity', 'matching', 'links')) {
    $source = Get-Content -Raw -LiteralPath (Join-Path 'evidence/parity/vue-router' "probe-$name.mjs")
    if (-not $source.Contains("'5.6.1'")) { throw 'Missing frozen version assertion' }
    [IO.File]::WriteAllText((Join-Path $p "probe-$name.mjs"), $source.Replace("'5.6.1'", "'5.7.0'"), [Text.UTF8Encoding]::new($false))
    node (Join-Path $p "probe-$name.mjs") (Join-Path $p 'node_modules/vue-router') > (Join-Path $p "vue-router-$name.tsv")
    if ($LASTEXITCODE -ne 0) { throw "Latest probe failed: $name" }
    git diff --no-index --ignore-cr-at-eol (Join-Path 'evidence/parity/vue-router' "vue-router-$name.tsv") (Join-Path $p "vue-router-$name.tsv")
    if ($LASTEXITCODE -ne 0) { throw "Latest probe output changed: $name" }
}
```

## 5.7.0 公共能力待验收清单

以下清单依据已校验 tarball 的 `package.json` 中 `exports`，
`dist/vue-router.d.ts`、`dist/createDataLoader-GM3UQnn7.d.ts`、
`vue-router-auto-routes.d.mts`、`dist/options-DXOt4xEN.d.mts`，
以及 `dist/experimental/*.d.ts` 读取；DevTools 行另核对生产包同源的
`dist/vue-router.cjs` 中 `src/devtools.ts` 实现。这里逐项记录能力与待办，不用导出符号数量推断覆盖率。

| 能力 | Apex 当前对应及未完成验收项 |
| --- | --- |
| 完整位置与历史 API | `RouterV2` 已有同步导航与单步 back/forward；还需纯 `resolve` 及 `href`/base、对象和命名目标、`replace`、force/state、任意 `go(delta)`，以及 `createWebHistory`/`createWebHashHistory` 的浏览器事件、监听移除和销毁、`listening` 微前端开关。 |
| 完整匹配与归一化记录 | 已有选定路径语法、别名和本组动态身份行为；还需完整参数语法与优先级、重复/可选参数的数组或缺省语义、完整参数反向生成、自定义查询编解码、函数/对象重定向、完整 `RouteRecordNormalized` 字段。新 `get_routes` 只公开路径、名字和规范别名路径；路由表变动引起组合 API 刷新仍未验收。 |
| 导航生命周期及异步 | 现有同步 guard 与 generation token 不能替代 `beforeEach`/`beforeResolve`/`afterEach`/`onError` 的阶段和撤销注册、异步 Promise/next 回调、记录及组件 enter/update/leave 守卫、失败/重定向/取消的完整钩子顺序。替换后历史重匹配仍需补齐重定向与守卫契约。 |
| Vue 组件与组合 API | `OutletContext`、命名视图和原生活动状态仅提供部分原生对应；仍需 `install(app)`、注入键和 `$router`/`$route`、响应式 `useRouter`/`useRoute`/`useLink`、完整 RouterLink 的 class/custom slot 与原生点击行为、RouterView 的渲染及 slot/props/组件生命周期，连同 KeepAlive、Transition、Suspense 和懒组件集成实测。 |
| SSR 初始化与客户端接续 | 内存历史差分不能证明 SSR。仍需服务器起始空位置、手动首导航、`isReady`、`loadRouteLocation` 的异步组件预载、每请求路由隔离、初始数据序列化与客户端接续验证。 |
| Vue DevTools | 仍需 Vue DevTools API 适配：导航时间线及失败分组、路由树搜索与活动状态、记录检查器、RouterLink/RouterView 组件标签与状态。Apex 自有日志或检查器不能自动计为此契约通过。 |
| 文件路由和构建工具链 | 仍需 `auto-routes`/`auto-resolver`/`auto`、目录和文件模式扫描、路由树和类型生成、`definePage` 与 `<route>` 块、命名/嵌套/分组规则、同步或动态导入、`extendRoute`/`beforeWriteFiles`、文件 watch 和 `handleHotUpdate`，以及 Vite/unplugin 各入口、自动解析与 Volar 路由类型/SFC 块集成实测。现有 Rust `TypedRoute` 不等于这些代码生成和类型校验能力。 |
| 包随附实验入口，单独验收 | 官方声明明确标记实验能力，尚无 Apex 等价验收：`experimental_createRouter` 与 fixed/dynamic resolver、路径/query/hash 参数解析器、`defineBasicLoader`/DataLoaderPlugin 的嵌套异步数据及 SSR、ScrollRestoration/useScrollRestoration、Pinia Colada loader 的缓存/refetch/refresh、Vapor RouterLink/RouterView。本组经典 `addRoute` 差分不能覆盖实验 resolver。 |

这些项目均保持未完成状态。Windows 原生路由测试、浏览器/Vue/SSR/构建工具链测试与跨平台测试应分别记录，
不能由某一组 Node 内存输出一致或路由符号已存在来替代。
