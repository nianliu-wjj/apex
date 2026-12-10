# Buttons/AhSiber_great-gecko-98.html

**原生候选，未通过。** 原作 Uiverse.io / AhSiber，[MIT](../LICENSE)。原始 HTML SHA-256 `170482bae9260e497b3a15e7f31ddeceafeafdeedaf86b9922b5ac5d4f26b030`。Apex 入口 [`examples/galaxy.rs`](../../../../crates/apex-runtime/examples/galaxy.rs)，未嵌入浏览器或执行样例代码。与首个按钮共享原生输入路径，但独立观察样式和状态。

![上 Chrome、下 Apex；从左到右为默认、悬停、鼠标按下、Tab 聚焦、Space 按住](comparison.png)

2026-12-11，Windows 25H2 `26300.7760`，Chrome `158.0.8127.108` / Playwright CLI `0.1.25`，Apex 离屏软件后端，196×86、1×。[Chrome 原始记录](chrome-results.json)包含各态外框、文字框、计算样式和实际点击。Chrome 为 [`Arial-ItalicMT`](chrome-fonts.json) 17px、1px 海绿色边、5px 圆角、CSS 非对称内距 `10px 14px 10px 12px`；悬停立即切换前景和背景，鼠标是系统默认箭头。Tab 焦点内侧顶部两行是 `#101010`；鼠标按下无焦点环。

| 状态 | RGB 最大通道差 >3 像素（全图 16,856 像素，居中前 → 后） | 其中文字裁剪区 `(19,16)–(73,42)` |
| --- | ---: | ---: |
| 默认 | 435 → 430 | 391 → 386 |
| 悬停 | 428 → 422 | 400 → 394 |
| 鼠标按下 | 428 → 422 | 400 → 394 |
| Tab 聚焦 | 443 → 438 | 391 → 386 |
| Space 按住 | 443 → 438 | 391 → 386 |

Chrome 与 Apex 软件后端各自的悬停与鼠标按下截图相同，Tab 聚焦与 Space 按住截图相同。内容盒居中后，Apex 文字像素仍低 1px，右边框参考宽 `77.15625`、Apex 宽 `77`，圆角与边缘有光栅差异；表中指标不代表放宽通过阈值。原生斜体使用字体自身斜体，缺失时倾斜字形轮廓；回归测试验证两级整形缓存与斜体遮罩确实相异。

Chrome `click` 事件的 `detail` 记录为指针 `[1]`（拖出释放不计），Tab 后 Space、Enter 各触发一次，记录为 `[0,0]`。Apex 测试验证指针点击/取消、默认光标、Tab 聚焦、Space 松开激活、AccessKit 角色/名称/Click、基准像素以及下一空闲帧不重绘。未实测此样例的其他后端、系统窗口及屏幕阅读器。

## 复跑

```powershell
$out = 'target/reference/galaxy-gecko'
New-Item -ItemType Directory -Force $out | Out-Null
cargo test --locked -p apex-runtime --example galaxy great_gecko_sample
cargo run --locked -p apex-runtime --example galaxy -- --sample great-gecko-98 --capture $out
cargo test --locked -p apex-text --all-features
```

按[台账](../README.md)核对 ZIP 后提取原始 HTML 字节。前置一行 `<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">` 和换行，保存为 `$out/reference.html`。只在回环地址提供该目录；以 Playwright CLI `open --browser=chrome http://127.0.0.1:<端口>/reference.html` 打开。于输出目录运行 `playwright-cli run-code --filename <仓库绝对路径>/evidence/parity/galaxy/probe-button.js --raw` 生成五态 PNG 和观测 JSON，之后关闭专用浏览器会话。
