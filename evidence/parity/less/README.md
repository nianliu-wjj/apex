# Less.js 4.9.1：父选择器、变量插值与颜色函数差分

2026-12-11，参考 `docs/ui-docs/REA-ATLAS.md` §52。用 Node 24.18.0 执行冻结的官方 npm `less@4.9.1` 包，登记 `gitHead` `1df9072ee9ebdadc791bf35dfb1dbc3ef9f1948f`，下载包的 SHA-512 与 npm `dist.integrity` 相符：

```text
sha512-orp15PfJvvNDIqJdVWzMI9Sjpjp3VTiw3sfvbB+67LlISTEn8uVT2EdYSuyl02BLvaftv6sdk9Umnxmm5rckmg==
```

[自编输入](parent-selectors.less)与[官方 CLI 实测输出](parent-selectors.lessjs.css)均入库。整份输出的规则、选择器次序和声明相同，差分只对齐行尾和选择器列表换行。覆盖隐式后代、多个 `&` 各自选择父分支、复合后缀、多级嵌套、单引用 `:not(&)`、保留属性值与反斜杠转义、函数内逗号、嵌套 `@media`。另有断言验证展开超限及复杂函数未支持时的原始诊断位置。未添加 Apex 运行依赖。

[插值输入](interpolation.less)与[官方 CLI 实测输出](interpolation.lessjs.css)逐行对照，覆盖跨两条父选择器、延迟求值与同名变量遮蔽、动态声明名和 CSS 自定义属性、普通/转义字符串、反斜杠和形似插值的字面量、带引号的 URL 与属性选择器，以及媒体查询特征值。当前规则头在父级变量域求值，声明在本级变量域求值。新增测试先复现旧编译器错误，再验证完整 CSS、原源码映射、缺失变量、循环引用和单次插值 1 MiB 上限。

```powershell
$p = (New-Item -ItemType Directory -Force target/reference/less-4.9.1).FullName
npm pack --ignore-scripts --pack-destination $p less@4.9.1
$pkg = Join-Path $p 'less-4.9.1.tgz'
$hex = (Get-FileHash -Algorithm SHA512 -LiteralPath $pkg).Hash
$actual = 'sha512-' + [Convert]::ToBase64String([Convert]::FromHexString($hex))
if ($actual -cne 'sha512-orp15PfJvvNDIqJdVWzMI9Sjpjp3VTiw3sfvbB+67LlISTEn8uVT2EdYSuyl02BLvaftv6sdk9Umnxmm5rckmg==') { throw 'Less archive integrity mismatch' }
npm install --ignore-scripts --no-audit --no-fund --prefix $p --save-exact $pkg
node "$p/node_modules/less/bin/lessc" evidence/parity/less/parent-selectors.less "$p/parent-selectors.css"
git diff --no-index --ignore-cr-at-eol evidence/parity/less/parent-selectors.lessjs.css "$p/parent-selectors.css"
node "$p/node_modules/less/bin/lessc" evidence/parity/less/interpolation.less "$p/interpolation.css"
git diff --no-index --ignore-cr-at-eol evidence/parity/less/interpolation.lessjs.css "$p/interpolation.css"
cargo test --locked -p apex-components --all-features --test less_compiler --test domain4_extensions
```

这不是 Less 全量验收，也不证明 Apex 样式匹配引擎支持这里所有 CSS 选择器。多父分支与复合函数内的多个引用/选择器列表尚未支持。插值仅验证简单变量名；属性查找链、非引号 URL、生成后再次插值和引用带引号的属性名称等边界尚未覆盖。Mixin、guard、import、extend 等也未完成。

## mix / tint / shade 的通道与透明度

[颜色输入](color-functions.less)与[冻结官方包输出](color-functions.lessjs.css)包含 24 个声明。先运行新增 Rust 差分测试，旧编译器将 `mix(#000000, #ffffff, 50%)` 输出成 `#636363`，官方输出为 `#808080`；省略权重、裸数权重、透明度和嵌套调用也不一致。根因是使用 OKLab 混色、过早限制权重，以及按所有逗号分割参数。

当前改用 Less 的 sRGB 通道/alpha 加权公式，省略权重取 50%，裸数 `25` 和百分数 `25%` 都取 25/100；保留超出 0–100 的权重，最终 CSS 才裁剪通道和 alpha。顶层逗号复用已有选择器扫描器，嵌套函数和变量中的中间通道/alpha 保持浮点精度，输出时才舍入。差分覆盖 `mix/tint/shade`、默认/显式/零/满/越界权重、3/4/6/8 位十六进制、逗号形式 `rgb/rgba` 与百分比通道、透明颜色端点、嵌套与变量精度；Rust 另验证原源码映射、缺失/循环变量、128 层深度和 1 MiB 单次颜色表达式上限。

```powershell
node target/reference/less-4.9.1/node_modules/less/bin/lessc evidence/parity/less/color-functions.less target/reference/less-4.9.1/color-functions.css
git diff --no-index --ignore-cr-at-eol evidence/parity/less/color-functions.lessjs.css target/reference/less-4.9.1/color-functions.css
cargo test --locked -p apex-components --all-features --test less_compiler --test domain4_extensions
```

该批仅验证整个声明值的上述颜色表达式；列表内函数、HSL/其他色彩空间、全部颜色关键字、`rgba(color, alpha)` 重载及完整 Less 值表达式仍待实现或验收。无效或尚不支持的颜色形式沿用原行为保留文本，不计为兼容通过；没有把 24 个声明计为 Less 全量覆盖。
