# Buttons/danilppzz_wet-ape-7.html

**原生候选，未通过。** 原作 Uiverse.io / danilppzz，[MIT](../LICENSE)，原始 HTML SHA-256 `8d6fdbb116016e701145801099ff43a23118f91f9807fd3c4d84b979e4b2f53b`。Apex 入口 [`examples/galaxy.rs`](../../../../crates/apex-runtime/examples/galaxy.rs)，不嵌浏览器，也不执行样例 HTML。

![上排 Chrome，下排 Apex；从左到右为默认、悬停、按下、键盘聚焦](comparison.png)

2026-12-11，Windows 25H2 `26300.7760`，Chrome `158.0.8127.108` / Playwright CLI `0.1.25`，Apex 离屏软件后端；148×86，比例 1×。表中差异为 RGB 最大通道差 >3 的像素数，分母 12,728；这是观察指标，不是调宽后的通过阈值。

| 状态 | 差异像素 | 观察 |
| --- | ---: | --- |
| 默认 | 512 | 内容区底色和上边中点命中；边界左上角被矩形描边涂黑，字形/像素与 Chrome 不同。 |
| 悬停 | 484 | 上边中点由 `#3e3e3e` 变为 `#ffffff`。 |
| 按下 | 1,276 | Chrome 保持白边；Apex 叠加主题焦点环。释放命中才激活，拖出释放不激活。 |
| 键盘聚焦 | 1,288 | Tab 可到达；Chrome 为 1px 深色 UA 轮廓，Apex 为双色主题环。 |

[Chrome 原始观测](chrome-results.json)：按键 Enter、Space 与指针点击各触发一次，事件 `detail` 为 `[0,0,1]`；角色为 `button`，名称为 `Submit`，指针为 `pointer`。Apex 离屏测试验证角色、名称、可执行的无障碍 Click、指针激活和取消、焦点顺序、空闲不重绘；还未实测样例的原生 Enter/Space 与光标，未覆盖 GPU/其他系统。参考外框 `[x,y,w,h] = [22,20,99.796875,48]`，候选 `[22,20,100,48]`。

## 复跑

```powershell
$out = 'target/reference/galaxy-first'
New-Item -ItemType Directory -Force $out | Out-Null
cargo test --locked -p apex-runtime --example galaxy
cargo run --locked -p apex-runtime --example galaxy -- --capture $out
# 不带参数可打开 Apex 原生窗口。
```

参考：按[台账](../README.md)核对 ZIP，取上述样例，原样附在 `<!doctype html><meta charset="utf-8">` 和换行之后。用本地 HTTP 服务在 Chrome 打开，不加全局 CSS。视口 148×86、DPR 1；捕获默认态，移动至 `(72,44)` 捕获悬停，主键按下但不释放捕获按下。释放后将指针移到 `(4,4)`、重载，然后 Tab 捕获键盘聚焦。用 `getBoundingClientRect()`、`getComputedStyle()` 与 `matches(':focus-visible')` 记录属性，并在页面按钮捕获实际 `click` 事件。
