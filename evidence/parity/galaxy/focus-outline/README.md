# 六个按钮 · 双层键盘焦点描边复测

2026-12-11，Windows 25H2 26300.7760，Chrome `158.0.8127.108`（Playwright CLI `0.1.25`），Apex 1× 离屏软件。固定参考仍为 [Galaxy 清单及 ZIP](../README.md)，Apex 修改前为 `b7542b5`；[30 态原始截图摘要与差异](five-states.csv)记录参考 PNG 和修改前后 PPM 的 SHA-256。下表 `>3/255` 只用来定位像素差，不是验收容差。

| 样例 | 暗描边外沿相对按钮盒 | Tab 聚焦 >3 前 → 后 | Space 按住 >3 前 → 后 |
| --- | --- | ---: | ---: |
| wet-ape-7 | 0 px | 500 → 500 | 500 → 500 |
| great-gecko-98 | 0 px | 438 → 438 | 438 → 438 |
| cuddly-zebra-68 | 自定义蓝描边，未改 | 820 → 820 | 820 → 820 |
| unlucky-tiger-39 | 外扩 1 px | 2,223 → 1,289 | 2,033 → 1,241 |
| fat-mule-63 | 外扩 1 px | 1,393 → 658 | 1,393 → 658 |
| yellow-skunk-98 | 0 px | 9,213 → 8,761 | 9,213 → 8,761 |

五个自动描边样例，每态在按钮上下直边中心各检查连续 3 个像素，共 **60/60** 个与 Chrome 相同：2 px `#101010` 暗描边、紧邻外侧 1 px 白描边。tiger 的白色抹去凸起阴影的一行；skunk 的白色覆盖模糊阴影的一行。默认、悬停、鼠标按住共 18 张 PPM 与修改前逐字节相同，zebra 自定义 Tab/Space 另外 2 张也不变。`keyboard_focus_halo_paints_and_invalidates_outside_the_hit_box` 验证指针焦点不显示、键盘切换后绘制与移除均标脏外缘、布局和命中盒不变。

用 [捕获命令](../README.md#按钮参考与原生五态对照) 对 CSV 中的每个路径分别复跑，全部高度 86，wet-ape 宽 148、yellow-skunk 宽 240、其余宽 196。自带描边的 zebra 不使用 `FocusRingSpec::with_halo`。单个原生按钮用 `cargo run --locked -p apex-runtime --example galaxy -- --sample <样例后缀> --capture <已存在的输出目录>`；两个回归命令为：

```powershell
cargo test --locked -p apex-components --test retained keyboard_focus_halo_paints_and_invalidates_outside_the_hit_box
cargo test --locked -p apex-runtime --example galaxy
```

本次只对齐已测直边几何，圆角抗锯齿、字体、阴影混色与跨后端仍有差异或未验，**不增加已通过样例数**。
