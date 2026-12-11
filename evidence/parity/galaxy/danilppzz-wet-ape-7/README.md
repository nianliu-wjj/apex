# Buttons/danilppzz_wet-ape-7.html

**原生候选，未通过。** 原作 Uiverse.io / danilppzz，[MIT](../LICENSE)，原始 HTML SHA-256 `8d6fdbb116016e701145801099ff43a23118f91f9807fd3c4d84b979e4b2f53b`。Apex 入口 [`examples/galaxy.rs`](../../../../crates/apex-runtime/examples/galaxy.rs)，不嵌浏览器，也不执行样例 HTML。

![上排 Chrome，下排 Apex；从左到右为默认、悬停、按下、键盘聚焦、Space 按下](comparison.png)

2026-12-11，Windows 25H2 `26300.7760`，Chrome `158.0.8127.108` / Playwright CLI `0.1.25`，Apex 离屏软件后端；148×86，比例 1×。表中差异为 RGB 最大通道差 >3 的像素数，分母 12,728；这是观察指标，不是调宽后的通过阈值。

| 状态 | 原始 → 描边/焦点 → 标签居中 → 默认行盒 → 内在尺寸 | 观察 |
| --- | ---: | --- |
| 默认 | 512 → 476 → 464 → 399 → 412 | 描边跟随 8px 圆角，不再填黑左上角。 |
| 悬停 | 484 → 500 → 488 → 423 → 436 | 描边变白；圆角抗锯齿仍有差异。 |
| 按下 | 1,276 → 500 → 488 → 423 → 436 | Chrome 与 Apex 各自的悬停和按下截图完全一致；不再误画焦点环。 |
| 键盘聚焦 | 1,288 → 512 → 500 → 435 → 448 | Tab 焦点环为 `#101010`，外框内上边中点两行与 Chrome 一致。 |
| Space 按下 | — → — → 500 → 435 → 448 | 双方仍可见键盘聚焦环，并保持按下语义。 |

Chrome 实际选择 [ArialMT](chrome-fonts.json)。在此前仅修复标签居中的阶段，四态各有 412 个差异像素在 `(43,34)–(100,56)`，原为 424。默认态亮字横向范围两边均为 `[48,96)`，[默认行盒修复](../typography/README.md)将 Apex 亮字垂直范围从 `[38,50)` 移到与 Chrome 相同的 `[37,49)`（三通道均 ≥200），但并未消除字形栅格差异。本轮默认态对照在同一标签裁剪区内，Chrome 有 301 个非灰阶像素，Apex 为 0；边缘通道覆盖差异不能仅靠位置偏移解释。零件级验证：软件与 GPU 圆角描边通过了 1.5× 离屏渲染逐像素对比（Vulkan、DX12），不等同于样例全画面 GPU 验收。

[Chrome 原始观测](chrome-results.json)：按键 Enter、Space 与指针点击各触发一次，事件 `detail` 为 `[0,0,1]`；角色为 `button`，名称为 `Submit`，指针为 `pointer`。Apex 离屏测试验证角色、名称、可执行的无障碍 Click、指针激活和取消、焦点顺序、空闲不重绘；[Windows 原生光标观测](windows-cursor.json)在 144 DPI 以 `GetCursorInfo` 验证了移入时系统箭头→手指、移出后恢复箭头。未覆盖样例全画面 GPU/其他系统。参考外框 `[x,y,w,h] = [22,20,99.796875,48]`，候选去掉了写死的宽高，`apex-box.json` 记录像素对齐后的实际布局 `[22,20,100,48]`。

[Chrome 按键记录](chrome-keyboard.json)：Enter 按下与重复按下各激活一次，不设 `:active`；Space 按下和重复时保持 `:active`，松开清除并激活一次；失焦（包括 Tab 移走）后松开不激活。Apex 同一按钮的运行时回归覆盖按下态、重复、失焦、禁用取消与快捷键超时；[Windows 原生事件探针](windows-keyboard.json)向该进程自有前台窗口投递 `WM_KEYDOWN` / `WM_KEYUP`，验证 Enter 的 `1/1/0` 与 Space 的 `0/0/1` 次激活，不是物理输入延迟测量。

## 复跑

```powershell
$out = 'target/reference/galaxy-first'
New-Item -ItemType Directory -Force $out | Out-Null
cargo test --locked -p apex-runtime --example galaxy
cargo run --locked -p apex-runtime --example galaxy -- --capture $out
cargo build --locked -p apex-runtime --example galaxy
# Windows 交互桌面上临时移动光标，完成后恢复。
python -B scripts/check-galaxy-windows.py target/debug/examples/galaxy.exe --keyboard
cargo test --locked -p apex-runtime --all-features --lib keyboard::tests
```

参考：按[台账](../README.md)核对 ZIP，取上述样例，原样附在 `<!doctype html><meta charset="utf-8">` 和换行之后。用本地 HTTP 服务在 Chrome 打开，不加全局 CSS。视口 148×86、DPR 1；捕获默认态，移动至 `(72,44)` 捕获悬停，主键按下但不释放捕获按下。释放后将指针移到 `(4,4)`、重载，然后 Tab 捕获键盘聚焦。用 `getBoundingClientRect()`、`getComputedStyle()` 与 `matches(':focus-visible')` 记录属性，并在页面按钮捕获实际 `click` 事件。

原生窗口键盘探针执行前先完成编译（Windows 上重链接会短暂锁住 EXE）。Chrome 按键记录可在上述本地页面打开后，用 `playwright-cli run-code --filename evidence/parity/galaxy/danilppzz-wet-ape-7/probe-keyboard.js --raw` 复跑。
