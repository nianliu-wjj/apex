# Less.js 4.9.1：父选择器差分

2026-12-11，参考 `docs/ui-docs/REA-ATLAS.md` §52。用 Node 24.18.0 执行冻结的官方 npm `less@4.9.1` 包，登记 `gitHead` `1df9072ee9ebdadc791bf35dfb1dbc3ef9f1948f`，下载包的 SHA-512 与 npm `dist.integrity` 相符：

```text
sha512-orp15PfJvvNDIqJdVWzMI9Sjpjp3VTiw3sfvbB+67LlISTEn8uVT2EdYSuyl02BLvaftv6sdk9Umnxmm5rckmg==
```

[自编输入](parent-selectors.less)与[官方 CLI 实测输出](parent-selectors.lessjs.css)均入库。整份输出的规则、选择器次序和声明相同，差分只对齐行尾和选择器列表换行。覆盖隐式后代、多个 `&` 各自选择父分支、复合后缀、多级嵌套、单引用 `:not(&)`、保留属性值与反斜杠转义、函数内逗号、嵌套 `@media`。另有断言验证展开超限及复杂函数未支持时的原始诊断位置。未添加 Apex 运行依赖。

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
cargo test --locked -p apex-components --all-features --test less_compiler --test domain4_extensions
```

这不是 Less 全量验收，也不证明 Apex 样式匹配引擎支持这里所有 CSS 选择器。多父分支与复合函数内的多个引用/选择器列表暂不支持；选择器级插值、mixin、guard、import、extend 等尚待实现或对照验证。
