# Buttons/suda-code_unlucky-tiger-39.html

**原生候选，未通过。** 原作 Uiverse.io / suda-code，[MIT](../LICENSE)。原始 HTML SHA-256 `2653510fa2f21a33eb6f6c81c4617d6e4c42432d9e6fa2b78122d36b06a5bbf9`。原生入口 [`examples/galaxy.rs`](../../../../crates/apex-runtime/examples/galaxy.rs)，不嵌入网页。

![上 Chrome、下 Apex；默认、悬停、鼠标按下、Tab 聚焦、Space 按住](comparison.png)

2026-12-11，Windows 25H2 `26300.7760`，Chrome `158.0.8127.108` / Playwright CLI `0.1.25`，Apex 离屏软件后端，196×86、1×。[Chrome 五态原始记录](chrome-results.json)与[字体记录](chrome-fonts.json)：基准盒为 `[8,8,160.09375,51]`，字体 `ArialMT` 18px，绿色填充 `#58cc02`、12px 圆角、4px 向下且无模糊的 `#58a700` 阴影；悬停不换色。指针或 Space 按住时盒与标签均下移 4px、外阴影消失。Apex 用同一位移更新绘制、命中以及 AccessKit 边界，布局与同级节点位置不变。指针拖出时仍下压，释放时恢复；[边界探针](chrome-edges.json)确认仅位于下移后底部的位置可完成点击，仅位于原顶部的位置不可完成点击。Apex 回归核对这两种释放位置、拖出取消、按住 Space 与松开激活、Tab、Enter、手型光标及 AccessKit 名称/Click。浏览器 DOM 事件目标和 `:hover` 更新时机不等同于 Apex 的指针捕获，不据此宣称事件等价。

| 状态 | RGB 有差异像素 | RGB 最大通道差 >3 像素 | 其中标签裁剪区 >3 像素 |
| --- | ---: | ---: | ---: |
| 默认 | 1,204 | 1,173 | 1,105 |
| 悬停 | 1,204 | 1,173 | 1,105 |
| 鼠标按下 | 1,182 | 1,181 | 1,105 |
| Tab 聚焦 | 2,236 | 2,223 | 1,105 |
| Space 按住 | 2,042 | 2,033 | 1,105 |

全图 16,856 像素；裁剪 `[24,20,153,44)`，按住时向下移 4 px。表中阈值仅用来定位差异，不改变验收标准。圆角覆盖、宽度取整、字形光栅和浏览器自动焦点描边仍有差异，未验收原生窗口、GPU、其他系统及实际读屏。该变更后重新采样，前 3 个候选的 15 张 Apex PPM 与变更前逐字节一致。

## 复跑

```powershell
$out = 'target/reference/galaxy-tiger'
New-Item -ItemType Directory -Force $out | Out-Null
cargo test --locked -p apex-components --test retained press_travel
cargo test --locked -p apex-runtime --example galaxy unlucky_tiger_sample
cargo run --locked -p apex-runtime --example galaxy -- --sample unlucky-tiger-39 --capture $out
```

按[台账](../README.md)核对归档和样例 SHA-256，给原始字节前置 `<!doctype html><meta charset="utf-8">` 和换行，只在回环地址提供 `/reference.html`（HTTP `Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'`）。以 `playwright-cli open --browser=chrome http://127.0.0.1:<端口>/reference.html` 打开，分别 `run-code --filename <绝对路径> --raw` 运行 [`probe-button.js`](../probe-button.js)、[`probe-platform-font.js`](../probe-platform-font.js)、[`probe-edges.js`](probe-edges.js)。保存 JSON 后关闭专用会话。
