# Anime.js 5.0.1 · 时间轴定位差分

**状态：80 个最新版轨道定位/采样用例及原有 16 个定位用例通过，另有 28 个数值边界探针，不代表 Anime.js 全库兼容。** 截至 2026-12-11 的官方最新稳定包为 `animejs@5.0.1`（MIT），发布于 2026-12-08，npm `gitHead` 为 `bfe397900d3a6309f39c82213e82b86d54a9b0bb`。源码及发布身份另见[生态版本冻结表](../ecosystem-versions-2026-12-11.json)。冻结包 `animejs-5.0.1.tgz` 的 SHA-256 为 `2400852b8818713c00010ae8f1cea12fd701e6c66e9982a4e2f30e460c6d1699`，npm integrity 为 `sha512-GHtCu9uDUcVxDjGFiZ5VGN5OZSt3KExdMrtITnRXYQIZXt8GmHeImjI5uno6lDXhdEQ0SIoWbqX73m1kFaDYhw==`。

## 最新参考夹具

[最新版动作](positions-5.0.1-steps.tsv)由[Node 探针](probe-positions-5.0.1.mjs)读取冻结发布包的 `dist/modules/index.cjs`，产生[80 条参考记录](positions-5.0.1.tsv)。每条记录依次为子轨道起点、公开总时长、子轨道时长、`seek(0)` 值、`seek(2.5)` 值。探针采用独立对象、`x: [0, 10]`、线性缓动与禁用自动播放；最后一个采样会按上游时间轴总时长钳制。

- 绝对位置支持负数、小数、指数与数字字符串的十六进制/二进制/八进制形式，以及 ECMAScript 的 BOM/NBSP 空白规则和超出 u64 的进制值；时间转换及相对计算按上游舍入为七位小数毫秒，包括正负半值边界。
- 省略位置（Rust `None`）使用时间轴终点；空字符串及空白数字字符串是绝对零。未知标签及其 `+=`、`-=`、`*=` 表达式回退到时间轴终点。
- `<` / `<<` 分别以最近加入轨道的结束 / 开始为锚点，空时间轴为零；锚点支持加减与乘法，且不依赖哪条轨道在时间上最晚结束。
- 标签支持相同的位置语法、负时间、分数、默认追加、重新定义与加减乘运算。标签不会延长时间轴总时长。
- `stretch` 保留有符号起点，缩放标签，从舍入后的子轨道终点重建偏移；覆盖分数比例、负轨道、所有轨道均结束于零之前、空时间轴伸长，以及缩放后再追加。非正目标时长不改变布局。
- 零时长轨道采用上游 `1e-7 ms` 对齐规则，负位置的 setter 结束于零。纯负轨道仍保留负偏移，公开总时长为 `1e-7 ms`。

Rust 对同一动作检查 DSL 与编译后轨道的起点、子轨道时长、总时长和真实采样；时间比较阈值为 `1e-9 ms`，标量输出因 Apex 使用 `f32` 而采用 `1e-5`。旧[16 条动作](timeline-steps.tsv)及[记录](positions.tsv)也已由 5.0.1 重放，参考值保持一致。额外测试覆盖无效参数不改变轨道状态、负偏移在时钟零点的进度、分数终点的 completion / seek / yoyo，以及原生 `Duration` 路径在大时间戳下的纳秒顺序。

Windows、Node 24.18.0：三个官方探针成功；`animejs_positions` 4 项、`animation` 7 项、`v4_animation_gestures` 4 项全部通过；对应 Clippy（`-D warnings`）通过。

## API 与时间精度

`PositionSpec` 的位置和运算数使用 signed `f64` 毫秒，`TimelineDsl::add` 保持原有 `Duration` 时长调用并接受可选位置。`add_milliseconds`、`label_at`、`stretch_milliseconds` 保留编写时间；`track_offset_milliseconds`、`track_duration_milliseconds`、`duration_milliseconds` 与 `sample_milliseconds` 可复核编译后的原值。未知标签回退集中在共享解析层。

基础 `Track::new(Duration, …)` 保持原来的整数纳秒验证与采样；`Track::from_milliseconds` 使用独立的 authored timing 分支，负偏移不会被饱和到零。`Player` 的单调时钟仍采用平台 `Duration`，其接口只能表达整数纳秒；分数终点到达时以 authored 终点采样，避免时钟舍入后仍差最后一帧。低于一纳秒的 authored 时间仍能通过毫秒接口精确定位及采样，不能据此声称桌面时钟可以调度亚纳秒帧。添加或编译轨道时，非有限数值、无效运算数或超出时钟范围的偏移绝对值、轨道时长或正终点返回错误；`stretch` 的非正、非有限或超出时钟范围的目标时长不改变布局。不模拟上游由不受支持的输入产生的 Infinity/NaN 状态。

[28 个数值边界记录](numbers-5.0.1.tsv)由[官方数值探针](probe-numbers-5.0.1.mjs)同时记录 JavaScript `Number` 与 5.0.1 `parseTimelinePosition`。hex/bin/oct 按 53 个有效位、guard/sticky 位与二进制指数作 ties-to-even 舍入，覆盖超过 128 位的有限数、奇偶半值、最大有限数及真实溢出。tiny/subnormal 按上游毫秒规则舍入为零。上游对 `1e303` 或最大有限数乘 `1e7` 会溢出为 Infinity；这些值远超平台时钟支持范围，Apex 在解析阶段保留原有限数，并在添加轨道的边界返回 `AnimationError::Duration`。这五个溢出案例是明确的边界处理差异，不计为上游运行结果相同。真正的 Infinity 在解析阶段拒绝。

```powershell
Get-FileHash target/reference/latest-2026-12-11/ecosystem/animejs-5.0.1.tgz -Algorithm SHA256
node evidence/parity/animejs/probe-positions-5.0.1.mjs target/reference/animejs-5.0.1/package
node evidence/parity/animejs/probe-timeline.mjs target/reference/animejs-5.0.1/package
node evidence/parity/animejs/probe-numbers-5.0.1.mjs target/reference/animejs-5.0.1/package
cargo test --locked -p apex-runtime --all-features -j 1 --test animejs_positions --test animation --test v4_animation_gestures
cargo clippy --locked -p apex-runtime --all-features -j 1 --test animejs_positions --test animation --test v4_animation_gestures -- -D warnings
```

## 未完成的 Anime.js 范围

仍需逐项实现并用官方 5.0.1 差分验收：嵌套与同步时间轴、子轨道 delay/loop/loopDelay、stagger/函数位置与 tweak register、完整回调与 Promise 生命周期、时间单位切换、时间轴 set/call/remove/revert 的上游语义、完整 easing/物理参数、关键帧与属性复合及 takeover、对象/DOM/SVG 属性和单位插值、浏览器 WAAPI、SVG/Text/拖拽/滚动/响应式与 editor 相关 API。已有 Apex 同名功能也需要最新版本对应证据。这些功能和总体性能/帧率未由本组位置夹具验收。
