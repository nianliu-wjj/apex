# 行高与多行按钮对照

这是公共排版夹具，不是 Galaxy 样例验收。[Chrome 实测](chrome.json)使用 Windows Chrome 158、1×；原生断言位于 `crates/apex-text/tests/shape.rs`、`crates/apex-components/tests/{css_stylesheet,retained}.rs`。在 68 px 宽、上下各有 8 px 内边距的两行按钮上，双方都得到 76 px 高（绝对行高 30 px）和 64 px 高（无单位倍率 1.5，字号 16 px）。每行分别横向居中；20 px 字号的子按钮继承 16 px 父元素的 `150%` 为 24 px，继承 `1.5` 为 30 px。Chrome Range 的宽度、墨迹像素与 Apex 字形坐标不作相等断言。

复跑：在回环 HTTP 上提供 `/reference.html`（空 HTML）和 `/cantarell.ttf`（Cargo 缓存 `font-test-data-0.10.2/test_data/ttf/cantarell_vf_trimmed.ttf`，SHA-256 见 JSON）。以 Chrome 打开该 HTML，执行 `playwright-cli run-code --filename <仓库绝对路径>/evidence/parity/galaxy/typography/probe.js --raw`。原生：`cargo test --locked -p apex-text -p apex-components --tests`。既有三个原生候选各 5 张 PPM 重拍与 `33e30fc` 基线逐字节一致；本轮未增加样例通过数。

## 字重与保留布局

[Chrome 字重记录](chrome-weight.json)验证绝对及相对字重边界（含 349.5 / 350、549.5 / 550 等）。复跑：`playwright-cli open about:blank --browser=chrome`，再 `playwright-cli run-code --filename <仓库绝对路径>/evidence/parity/galaxy/typography/probe-weight.js --raw`。CSS 继承、`bolder` / `lighter`、无效声明及变量回退有原生断言；`Element::font_weight`、`font-semibold` 与 `ComputedStyle::apply_to` 共用测量、字形绘制及编辑的文字样式。保留按钮从 400 切到 600 时重新测量且墨迹改变；用同一字重再同步不重排。CSS 保留计算字重的小数，应用到原生整数字重时才舍入。未覆盖状态驱动的字重重排或全文字体度量等价。原有四个候选的 20 张 PPM 与 `3a67bc6` 基线逐字节一致。

## 默认行高与基线

浏览器式按钮的 `line-height: normal` 使用 Parley 的逻辑像素量化布局：先舍入字体上升部、下降部及行间距，再计算行盒和基线。字形 advance 不做整像素舍入；常规 Apex 控件和显式行高不变。普通与按视口分区的 shape 缓存区分此选项，保留树切换样式时重新计算测量。

[Chrome 记录](chrome-normal.json)覆盖 6 个字号。使用同一份截短 Cantarell 字体及三个可编码字符 `ill`；CDP 确认实际三个字形均来自 Cantarell-Regular 而非系统回退。Apex 断言行盒、基线完全相同；宽度对照容许最多 1/64 CSS px（仅此逻辑排版夹具），量化前后的原生 advance 完全相同。交替读取两类缓存也有回归测试。复跑时按本页首节提供字体和 `/reference.html`，将 HTML 内容设为：

```html
<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; font-src 'self'">
<style>@font-face {font-family: Fixture;src:url(cantarell.ttf)}button{font:16px Fixture;color:#000;border:0;padding:0;margin:0}</style>
<button>ill</button>
```

执行 `playwright-cli run-code --filename <仓库绝对路径>/evidence/parity/galaxy/typography/probe-normal.js --raw`；JSON 的 `fontSha256` 为单独计算的字体哈希。原生执行 `cargo test --locked -p apex-text -p apex-components --tests`。

2026-12-11，按 [Galaxy 复跑流程](../README.md)重拍六例原生候选，五态交互断言均通过。与相同的冻结 HTML / Chrome 158 参考图对照，以下为各状态 RGB 最大通道差 >3 的像素数，`cc21821`（改动前）→ 本轮。计数用于定位差异，不是验收阈值。

| 样例 | 默认 | 悬停 | 按下 | 键盘聚焦 | Space 按下 |
| --- | ---: | ---: | ---: | ---: | ---: |
| wet-ape-7 | 464 → 399 | 488 → 423 | 488 → 423 | 500 → 435 | 500 → 435 |
| great-gecko-98 | 430 → 370 | 422 → 355 | 422 → 355 | 438 → 378 | 438 → 378 |
| cuddly-zebra-68 | 763 | 763 | 820 | 820 | 820 |
| unlucky-tiger-39 | 1,173 → 985 | 1,173 → 985 | 1,181 → 993 | 1,289 → 1,101 | 1,241 → 1,053 |
| fat-mule-63 | 515 → 430 | 529 → 445 | 529 → 445 | 658 → 573 | 658 → 573 |
| yellow-skunk-98 | 9,165 → 8,893 | 9,614 → 9,345 | 9,614 → 9,345 | 8,761 → 8,489 | 8,761 → 8,489 |

`cuddly-zebra-68` 的五张原生 PPM 逐字节未变。首例用零尺寸行内基线标记确认 Chrome 基线为 y=49，亮字纵向范围现在同为 `[37,49)`；其余差异仍包括抗锯齿和字形栅格化。本轮没有引入每样例偏移，没有扩展到其它字体策略、DPI 或 GPU 验收，**0/3,802** 样例通过。
