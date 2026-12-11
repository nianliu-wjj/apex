# Windows 连续掉帧门禁与压力场景

**未证明原生性能达标；完整复检仍为 0/3。** 2026-12-11 用户确认：连续两个
原生提交间隔都超过 `1000 / 实际目标 Hz`，即判连续掉帧失败；物理显示单独验收。
该条件独立于既有 FPS、p95、同步/渲染耗时、后端及绘制调用门槛。

工作台在两秒预热之后记录每次提交间隔与连续超预算次数。正常间隔只重置当前
次数，整轮最大次数保留到 60 秒结束；`max_consecutive_late_intervals >= 2`
使 GPU 和软件都失败。阈值严格使用 `>`，未增加误差豁免。最终日志输出整轮最大值。

[旧实现失败](before.txt)：100 个间隔中两次超预算，无论分开还是相邻，p95 都为
8 ms，FPS 合格；旧门禁错误接受相邻超预算。[修复后](after.txt)工作台 23 项单元
及 7 项集成测试通过，新增测试同时验证分开的两次可通过、相邻两次失败且后续
正常间隔不能掩盖这段连续掉帧。[Clippy](clippy.txt)及全仓格式检查通过。

测量脚本要求读取最大连续超预算次数；旧产物缺此字段时拒绝样本，不能默认为零。
`--scenario table` 保留十万行表连续滚动，`--scenario stress` 使用已有
`--benchmark` 的 256 张动画卡片与完整工作台 HUD。分别校验 60 秒日志场景、
后端、客户区和暴露检查，压力卡片不要求表滚动计数。汇总分别记录提交节奏子项
与工作台全部内部门槛，不用其中一个的通过替代另一个。

```powershell
cargo test --locked -j 1 -p apex-workbench --lib --test workbench
cargo clippy --locked -j 1 -p apex-workbench --lib --tests -- -D warnings
cargo fmt --all -- --check
python -B scripts/test_measure_winc_windows.py
python -B scripts/measure-winc-windows.py cadence target/winc-windows/table-120-strict --client-px 1620 1110 --target-hz 120 --scenario table
python -B scripts/measure-winc-windows.py cadence target/winc-windows/stress-120-strict --client-px 1620 1110 --target-hz 120 --scenario stress
```

Python 六项检查通过，其中新增两项覆盖四档节奏合格但连续次数超限仍失败、
无效次数拒绝，以及旧记录缺计数不能通过。目录须不存在，尺寸须按当前设备校准。
其余刷新率分别复跑；165 Hz 显示器上的 180 Hz 无同步提交不证明 180 Hz 物理显示。
本组尚未运行新产物的五轮原生帧率、输入、启动、RSS、发布体积及完整编辑器测试，
macOS/Linux 也未实测。
