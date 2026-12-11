# CPUI 软件损伤历史接入

2026-12-11。参考冻结 CPUI 0.2.1 commit `4715737c9184addf1b7f8532bb0166b3d21c8ff3` 的 `crates/cpui-render/src/renderer.rs:318` HISTORY=4、`:336` plan 与成功呈现后的历史记录；完整源码身份见本目录 inventory.json/source-manifest.sha256。本阶段补充真实 presenter 调用，不把候选清单当作全部功能分母。

已应用改动：MultiBufferDamage 新增 `record_presented_frame`、`resolve_with_current`，不引入 content hash；只有成功呈现后入队，包括空损伤帧，回收最旧矩形 Vec。`max_age` 为已完成帧容量，新方法需要 age-1 个历史，四帧容量支持 age1..5；age0/6、历史不足与当前/历史 full 全绘。旧 `commit_frame`/`resolve_for_age` 行为保留。

SoftwarePresenter 保留 age1 状态一致时借用原 damage；其他年龄合并 current 与历史。尺寸/背景/scale 变化、任何错误或不可绘 None 使历史失效；下一成功帧以 full 重建，确保旧缓冲不会漏掉状态变化。全部 `?`/None 返回经过同一私有生命周期对象，接受真实 `Result<Option<(Duration, Duration)>, RenderError>`，错误原样返回，不能成功前提交历史。FrameBuffer::draw_to 文档明确调用者需覆盖缓冲上次绘制以来全部内容变化。

应用补丁 SHA256 `848016fa635c4d278c003d67a131e1e258de2030f3d59e719f159a7312a8261f`；应用前 git apply --check --whitespace=error-all、应用后五个 owned 文件 Rustfmt edition 2024 check 与 git diff --check 已通过。2026-12-11 顺序完成局部验证：scene 全目标全 feature 32/32、runtime 新 presenter 生命周期 4/4、既有错误原因回归 1/1、software 损伤/边界 4/4，共 41 通过、0 失败、0 忽略；scene/runtime/software 全目标全 feature Clippy -D warnings 退出 0。命令、原始日志 SHA 和新源码 raw/LF 身份见 damage-history-verification.json。本补丁后的正式性能复测仍待执行。

八个新增行为测试均已通过：三个公开历史行为测试、一个暖 ring/矩形存储身份稳定测试、四个共享生产生命周期/像素测试。像素案例完成 1..6 缓冲×三种 scale×48 帧=864 次比较，年龄仅计成功呈现；含空损伤、真实 Framebuffer Scale 错误注入、resize/background/scale 变化及部分屏外圆角 Quad，age1..5 实际局部栅格、age6 全绘。真实 BufferLength/Framebuffer Scale/Extent 错误与零尺寸 None 后验证历史失效和恢复；这些是 headless 生命周期测试，不是系统 present 失败注入。

原有 apex-reviewed-source.sha256 与 verification.json 保持为接入前静态评审快照，没有用新源码摘要冒充旧清点通过。新改动的实际测试源码身份独立记录在 damage-history-verification.json；Windows 工作树 CRLF 与 LF 候选的摘要分别保存。

[五份原始验证日志](damage-history-checks/cargo-test-runtime-presenter.txt)已提交到 `damage-history-checks/`，各日志长度和 SHA 保存在 [验证记录](damage-history-verification.json)，可据此复核上述局部结果。

Windows native 仍调用完整 `buffer.present()`。锁定 softbuffer 0.4.8 的 Win32 age 仅 0/1，age2..5 无法在该 Windows 硬件路径证实；多年龄测试不能算 native 实测。局部 BitBlt、系统无效区与 GDI flush 仍单列缺口，不修改 unsafe_code=forbid。macOS/Linux 保留实现路径，当前未实测。

CPUI 国际化、触摸编辑菜单等确认缺口以及九框架完整分母/性能验收仍未完成，完整复检达标仍为 0/3。
