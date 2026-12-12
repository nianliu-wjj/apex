# Floem scoped actions/channels：真实双原生窗验收候选

本目录只准备候选，没有应用、编译、运行 Cargo/native、改正式 evidence 或执行 Git。依赖上一份冻结 `floem-scoped-review-proposed` 的最终三个公开 ViewHost API（manifest `1b7eca956f143f8432ef3637b4fb5e69d617697bb8e685fc6dfb704dffdb151c`），不修改它。参考验收版本仍为截至 2026-12-11 的 Floem 0.2.0。没有新增依赖、生产逻辑或通用 harness。

生产补丁只新增 `crates/apex-runtime/examples/scoped_multi_view.rs`。runtime 自动发现 example，不需要 Cargo manifest 改动或 native-webview feature。根后续应用 scoped review 的 combined-production.patch 后，再应用本目录 changes.patch；本目录没有重写那九个路径。

实际 `run_views_with_observer` 创建 ID 1/2 两个原生窗口；每窗独立 graph、ViewHost、Owner、三个公开 API、FIFO observer 和 FrameRequester。两个外部 Owner 在整个 native loop 返回后仍由 main 保留，用于证明窗口清理会取消 delivery，而不是提前关闭外部 Owner 代替窗口析构。每窗 builder 只构造 `Element::text(...).key("status")`，验收文本来自 `on_view_layout` 查找已挂载 Ui，再在实际 on_presented 记日志。

每窗创建型频道使用 `create_signal_from_channel`，更新型频道写已有 `Signal<Option<Payload>>`。Payload 故意不实现 Clone/PartialEq，effect 通过 with 逐值观察。窗1必须收到 created `[3,3,4]`/updated `[7,7,8]`，窗2收到 `[13,13,14]`/`[17,17,18]`；不同标记检出错窗路由，重复值检出逐值丢失。窗口 label 可以跳过同一帧中的中间值，逐项观察由 effect FIFO 证明，不能把渲染帧数当每项都有独立呈现。

Ready 前直接 enqueue action1。worker 等两窗都实际呈现 action1/两个空频道，然后单次等待 200ms，才发送 action2 和两个频道 burst。此阶段没有手工 FrameRequester 请求，observer.on_frame 故意返回 false、输入被关闭，因此必须依靠真正 external pending/wake 驱动安静窗口同步。双窗最终文本确认之后才各显式请求八次 frame，验证 weak requester 入口仍有效；不要求八次恰等于某个帧数。

随后只设置第一窗 close flag 并请求其 Frame，既有 scope-aware close 关闭该窗；第二窗保持存活。worker 等到 Probe Closed 和未执行 late action 捕获 CloseMarker 的析构 DeliveryClosed 两个通知，解决 host/observer Drop 次序可能交错的问题；cleanup 已先置 alive=false，再析构 callback。之后 late FnOnce 必须返回原 payload 9，第一窗 weak 必须 false。外部 Owner 仍存活。

窗2再收到 created15、updated19,19,20、action3，并必须真实呈现该 label，随后独立关闭；窗2也等待两个清理通知并检查 late sender/weak。每窗最终完整 FrameStats 与实际 run_views 返回统计相等，检查 GPU/software 请求后端。源码中的 PASS 是未来运行结果，不能当已通过。只设置一个有限 watchdog，不建立 UI 轮询。工作线程对呈现/关闭使用 channel timeout；单次短等待用于确保阶段和给 HWND 观察留窗口，不声称性能。

`collect-native.py` 为根未来执行准备，复用当前 `scripts/check-native-view-windows.py` 的 Win32 API。每个 backend 单独进程；按 PID/title 找两个不同 HWND 并保存所有实际 owner/visible/IsWindow/DPI/client/timestamp，也保存明确第一 HWND 销毁后第二 HWND 仍可见的样本。原 stdout/stderr、异常、cleanup-before-poll、collector kill、process exit、parsed labels/FIFO/完整 raw FrameStats 都保留；数据/采样/进程任一失败不通过。Python fixture 只检查 parser 拒绝漏值、错窗、错误后端、缺初帧/late/PASS 和错误关闭顺序，不能代替真实 native。

根串行检查建议（保留每轮 raw/exit/source-before/source-after）：

```powershell
cargo test --locked --offline -j1 -p apex-reactive -p apex-runtime --all-targets --all-features
cargo clippy --locked --offline -j1 -p apex-reactive -p apex-runtime --all-targets --all-features -- -D warnings
cargo build --locked --offline -j1 -p apex-runtime --example scoped_multi_view
```

检查目录采用已有 checks.json（每项 command/exit_code/source_unchanged）和原字节相等的 source-before/source-after.json 后，可冻结并采样：

```powershell
python -B target/reference/floem-scoped-native-multi-proposed/freeze-binary.py <checks目录> <新冻结目录>
python -B target/reference/floem-scoped-native-multi-proposed/collect-native.py <新冻结目录> <新采样目录>
```

freezer 不执行 Cargo/native/Git，按成功 build 命令核对当前源码、冻结 EXE、source 和 helper 哈希；collector 再核冻结字节，输出独占新目录，绝不覆盖旧日志。采集结果只为功能验收；没有物理 scanout、参考像素、严格 FPS/帧率或完整 Floem/全部目标通过声明。当前 source worktree 是否保持 frozen 全域不在 collector 内重新扫描；执行的是固定 EXE，冻结身份明确对应 build 检查源码。
