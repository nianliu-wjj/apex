# Buttons/amralashi_fat-mule-63.html

**原生候选，未通过。** 原作 Uiverse.io / amralashi，[MIT](../LICENSE)。原始 HTML SHA-256 `255cd9aafd5995d47cfdf1abf140a1fa4451bcf8f0ff4cadc61d62bb52a15792`。原生入口 [`examples/galaxy.rs`](../../../../crates/apex-runtime/examples/galaxy.rs)，不嵌入网页。

![上 Chrome、下 Apex；默认、悬停、鼠标按下、Tab 聚焦、Space 按住](comparison.png)

2026-12-11，Windows 25H2 `26300.7760`，Chrome `158.0.8127.108` / Playwright CLI `0.1.25`，Apex 离屏软件后端，196×86、1×。[Chrome 五态记录](chrome-results.json)报告按钮盒 `[8,8,160,48]`、标签盒 `[62.234375,23,51.53125,17]`、无边框、CSS 半径 48px（按盒尺寸限制为 24px）和箭头光标。[字体记录](chrome-fonts.json)确认 `600 16px Arial` 选中 `Arial-BoldMT`。四色 sRGB 渐变从 `135deg` 瞬时切为悬停、按下的 `100deg`；焦点不改变渐变，Tab 后显示自动描边。Apex 离屏场景核对五态采样、点击与拖出取消、Tab、Space 与 AccessKit 观察；Chrome 探针独立记录一次鼠标和两次键盘激活，不替代原生窗口事件测试。

| 状态 | RGB 有差异像素 | RGB 最大通道差 >3 像素 | 其中标签裁剪区 >3 像素 |
| --- | ---: | ---: | ---: |
| 默认 | 3,743 | 515 | 373 |
| 悬停 | 3,460 | 529 | 373 |
| 鼠标按下 | 3,460 | 529 | 373 |
| Tab 聚焦 | 4,287 | 1,393 | 373 |
| Space 按住 | 4,287 | 1,393 | 373 |

每态全图 16,856 像素；标签诊断区 `[58,20,117,45)`。在内部 `[28,12,148,52)` 排除标签后，其余 3,325 像素每态最大通道差均为 1。阈值仅用于定位差异。字形、圆角抗锯齿、自动焦点描边、原生窗口事件及跨平台绘制未验收。独立 GPU 回读夹具在 Windows DX12、Vulkan（NVIDIA RTX 4060 Laptop）核对了软件/GPU 的多色标渐变、透明色标、同位置硬切边及未变化时不上传；它不是本样例的 GPU 窗口或性能验收。此前四个候选的 20 张 Apex 离屏 PPM 逐字节未变。

```powershell
$out = 'target/reference/fat-mule-63'
New-Item -ItemType Directory -Force $out | Out-Null
cargo test --locked -p apex-components --test p6_tailwind_unocss_engine angular_gradient
cargo test --locked -p apex-runtime --example galaxy fat_mule_sample
cargo run --locked -p apex-runtime --example galaxy -- --sample fat-mule-63 --capture $out
```

浏览器复跑：[核对归档和样例 SHA-256](../README.md)，在原始字节前加 `<!doctype html><meta charset="utf-8">` 和换行，只通过回环地址 `/reference.html` 提供该页面（HTTP `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'`）。在捕获目录以 `playwright-cli open --browser=chrome http://127.0.0.1:<端口>/reference.html` 打开，分别用 `run-code --filename <绝对路径> --raw` 运行 [`probe-button.js`](../probe-button.js)、[`probe-platform-font.js`](../probe-platform-font.js)，记录 JSON 后关闭专用会话。
