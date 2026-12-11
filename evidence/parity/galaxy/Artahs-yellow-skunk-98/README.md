# Buttons/Artahs_yellow-skunk-98.html

**原生候选，未通过。** 原作 Uiverse.io / Artahs，[MIT](../LICENSE)。[参考快照、源字节与探针哈希](reference.json)；原生入口 [`examples/galaxy.rs`](../../../../crates/apex-runtime/examples/galaxy.rs)，不嵌入网页。

![上 Chrome、下 Apex；默认、悬停、鼠标按下、Tab 聚焦、Space 按住](comparison.png)

2026-12-11，Windows 25H2 `26300.7760`，Chrome `158.0.8127.108` / Playwright CLI `0.1.25`，Apex 离屏软件后端，240×86、1×。[五态记录](chrome-results.json)：按钮盒 200×50，从 `(8,8)` 开始；3 px 边框、7 px 半径，`600 16px Arial`，[实际命中 `Arial-BoldMT`](chrome-fonts.json)，标签为 `Enter the game`。默认背景 `#730603`，悬停与指针按下为 `#a50000`；按下不移动。阴影同时包含 1.5 px 模糊、2 px 扩张的黑色内阴影和 15 px 模糊、3 px 扩张的黑色外阴影；标签有 `(2,1)` 黑色硬阴影。Chrome 探针记录鼠标一次和 Space/Enter 两次激活；Apex 离屏检查边界、光标、鼠标激活、拖出取消、Tab、Space 和 AccessKit 激活。

原生场景验证同类阴影按声明逆序绘制，外阴影在填充后方但不会丢到祖先背景后方，内阴影从边框内侧开始，标签阴影复用字形蒙版且不改变布局。前五例的 25 张 Apex PPM 逐字节未变。

| 状态 | RGB 有差异像素 | RGB 最大通道差 >3 像素 | 其中标签裁剪区 >3 像素 |
| --- | ---: | ---: | ---: |
| 默认 | 11,601 | 9,165 | 945 |
| 悬停 | 11,545 | 9,614 | 946 |
| 鼠标按下 | 11,545 | 9,614 | 946 |
| Tab 聚焦 | 11,633 | 9,213 | 945 |
| Space 按住 | 11,633 | 9,213 | 945 |

每态 20,640 像素。标签诊断区 `[46,21,171,50)`。两端的顶部中心 3 px 边框颜色一致，未受阴影影响的内部底色也一致；解析阴影并非 Chrome 的模糊和混色，默认 `(108,7)` 的灰度为 Chrome 93 / Apex 165，`(108,12)` 为 Chrome `(27,1,1)` / Apex `(0,0,0)`。此外仍有字形、圆角、键盘焦点白色外缘差异；未跑本例的原生窗口、GPU 或跨平台验收。

[准备固定 ZIP 与 Playwright CLI](../README.md#按钮参考与原生五态对照)，使用不存在的输出目录：

```powershell
$out = 'target/reference/yellow-skunk-98-rerun'
python -B scripts/audit-galaxy.py $zip --capture-button 'Buttons/Artahs_yellow-skunk-98.html' --size 240 86 --output $out --playwright-cli $cli
cargo test --locked -p apex-components --test p1_elevation_shadow_ring_layer_wiring
cargo test --locked -p apex-runtime --example galaxy yellow_skunk_sample
cargo run --locked -p apex-runtime --example galaxy -- --sample yellow-skunk-98 --capture $out
python -B scripts/compare-galaxy-button.py $out $out "$out/comparison.png"
```
