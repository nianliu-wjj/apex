# 行高与多行按钮对照

这是公共排版夹具，不是 Galaxy 样例验收。[Chrome 实测](chrome.json)使用 Windows Chrome 158、1×；原生断言位于 `crates/apex-text/tests/shape.rs`、`crates/apex-components/tests/{css_stylesheet,retained}.rs`。在 68 px 宽、上下各有 8 px 内边距的两行按钮上，双方都得到 76 px 高（绝对行高 30 px）和 64 px 高（无单位倍率 1.5，字号 16 px）。每行分别横向居中；20 px 字号的子按钮继承 16 px 父元素的 `150%` 为 24 px，继承 `1.5` 为 30 px。Chrome Range 的宽度、墨迹像素与 Apex 字形坐标不作相等断言。

复跑：在回环 HTTP 上提供 `/reference.html`（空 HTML）和 `/cantarell.ttf`（Cargo 缓存 `font-test-data-0.10.2/test_data/ttf/cantarell_vf_trimmed.ttf`，SHA-256 见 JSON）。以 Chrome 打开该 HTML，执行 `playwright-cli run-code --filename <仓库绝对路径>/evidence/parity/galaxy/typography/probe.js --raw`。原生：`cargo test --locked -p apex-text -p apex-components --tests`。既有三个原生候选各 5 张 PPM 重拍与 `33e30fc` 基线逐字节一致；本轮未增加样例通过数。

## 字重与保留布局

[Chrome 字重记录](chrome-weight.json)验证绝对及相对字重边界（含 349.5 / 350、549.5 / 550 等）。复跑：`playwright-cli open about:blank --browser=chrome`，再 `playwright-cli run-code --filename <仓库绝对路径>/evidence/parity/galaxy/typography/probe-weight.js --raw`。CSS 继承、`bolder` / `lighter`、无效声明及变量回退有原生断言；`Element::font_weight`、`font-semibold` 与 `ComputedStyle::apply_to` 共用测量、字形绘制及编辑的文字样式。保留按钮从 400 切到 600 时重新测量且墨迹改变；用同一字重再同步不重排。CSS 保留计算字重的小数，应用到原生整数字重时才舍入。未覆盖状态驱动的字重重排或全文字体度量等价。原有四个候选的 20 张 PPM 与 `3a67bc6` 基线逐字节一致。
