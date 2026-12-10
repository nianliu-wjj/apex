# Buttons/mrhyddenn_cuddly-zebra-68.html

**原生候选，未通过。** 原作 Uiverse.io / mrhyddenn，[MIT](../LICENSE)。原始 HTML SHA-256 `9a596b368af626ce94752495dafc3a613cc8e4482b13bf14eb0528aa00bf4008`。原生入口 [`examples/galaxy.rs`](../../../../crates/apex-runtime/examples/galaxy.rs)，不嵌入浏览器。

![上 Chrome、下 Apex；从左到右为默认、悬停、鼠标按下、Tab 聚焦、Space 按住](comparison.png)

2026-12-11，Windows 25H2 `26300.7760`，Chrome `158.0.8127.108` / Playwright CLI `0.1.25`，Apex 离屏软件后端，196×86、1×。[Chrome 原始记录](chrome-results.json)包含元素几何、字号、渐变、焦点与真实点击。按钮边框盒均为 `[8,8,150,30]`、圆角 7px；无悬停变色。普通焦点（含鼠标按下）切换至第二条渐变并在外侧增加 3px `#4faefc` 描边；不是仅键盘可见的焦点样式。

| 状态 | RGB 最大通道差 >3 像素（全图 16,856 像素，改前 → 改后） | 其中文字区域 `[17,151)×[11,35)` |
| --- | ---: | ---: |
| 默认 | 1,104 → 763 | 1,056 → 715 |
| 悬停 | 1,104 → 763 | 1,056 → 715 |
| 鼠标按下 | 1,162 → 820 | 1,058 → 716 |
| Tab 聚焦 | 1,162 → 820 | 1,058 → 716 |
| Space 按住 | 1,162 → 820 | 1,058 → 716 |

两边默认与悬停各自像素相同，鼠标按下与两种键盘状态也各自相同。所有状态无遮挡内列 `x=20, y=8..37` 的渐变最大通道差为 1；同列 `y=5..7` 聚焦描边三行色值一致。Windows Chrome 将 `sans-serif` 解析为 [Microsoft YaHei](chrome-fonts.json)，不是原候选的 Arial。候选改用同字体并居中后，默认态亮字像素框（各通道 ≥200，右下不含）从 `(21,16)–(129,28)` 移至 `(26,17)–(141,30)`，与 Chrome 相同。字体内部像素与圆角边缘仍不一致；未验证其他平台的泛型字体选择。表中阈值只用于描述差异，不是通过规则。

Chrome 的鼠标点击/拖出取消记录为 `[1]`；Tab 后 Space、Enter 各激活一次，记录为 `[0,0]`。Apex 离屏测试覆盖同控件指针点击/取消、默认光标、Tab、Space 松开激活和 AccessKit 名称、按钮角色及 Click。另在 Windows 真 Vulkan、DX12 适配器上验证了带透明端点、层不透明度及圆角的 sRGB 渐变夹具，与软件结果逐通道比较通过；不等于此样例在 GPU、原生窗口或屏幕阅读器通过。

## 复跑

```powershell
$out = 'target/reference/galaxy-zebra'
New-Item -ItemType Directory -Force $out | Out-Null
cargo test --locked -p apex-runtime --example galaxy cuddly_zebra_sample
cargo run --locked -p apex-runtime --example galaxy -- --sample cuddly-zebra-68 --capture $out
cargo test --locked -p apex-software --test raster_transparent
$env:WGPU_BACKEND = 'vulkan' # 另以 dx12 复跑
cargo test --locked -p apex-render --lib quads::tests::quads_images_and_shaped_glyphs_match_software -- --ignored --exact
```

按[台账](../README.md)核对 ZIP 后提取原始 HTML 字节，用和[斜体按钮](../AhSiber-great-gecko-98/README.md#复跑)相同的 CSP、回环地址与五态探针生成 Chrome 记录。
