# 共享 Fluent 真双窗原生验收候选

候选仅新增 `crates/apex-app/examples/fluent_multi_view.rs`，并在 `apex-app/Cargo.toml` 添加显式 `required-features = ["i18n-fluent"]` 的 example 条目，没有新依赖或新生产逻辑。实现复用已提交的 Fluent core/binding 和实际 `run_views_with_observer`。本目录尚未应用，没有执行 Cargo、Rust 类型检查或原生样例。

两个初始原生窗口各拥有独立的 Reactive、FluentBinding、FluentObserver 和真实 ViewHost，共享同一个 FluentI18n。builder 只构造 `Text.key("title")`；验收值来自 `on_view_layout` 对已经挂载的 Ui 查找，并只在 `on_presented` 记录。每窗必须顺序呈现 `English → Français → Updated Français`。

登记竞态在每窗安装原生弱请求器之前发生：修改不参与 title 显示的 `race` 资源，使已注册 observer 的 revision 落后，同时保留最初的英文文本。两窗都必须在实际 Frame 回调中转移 revision，worker 等待两个转移及两个英文呈现后才推进。第一窗也可能收到第二次登记修改的正常广播，最后登记的第二窗必须依靠安装补偿恢复丢失唤醒；登记阶段不发手工帧请求，并关闭样例输入处理以排除指针 deadline 替代唤醒。每个固定 revision 的 Frame 中，调用两次现有 FluentObserver；第二次必须返回 false。两个登记转移均确认后，worker 才分别发送八次真实弱请求器 burst；worker/UI 可交错，不转换成统一的原生帧数断言。

两窗呈现替换文本后，worker 调用相同 locale、未匹配 locale 和相同 catalog，并观察一次 200ms 安静窗口；revision 与两窗 Frame callback 计数必须不变。只设置一个 10 秒 watchdog，不建立周期 UI deadline，不用 worker 轮询。stdout 另存两端 presentation 计数，允许辨别观察开始时仍在完成的 GPU 呈现；这些计数不成为替代帧率门禁。

随后 worker 只请求第一窗关闭，关闭帧不改变视觉内容，用于检查软件 renderer idle 时的局部关闭。Probe 在 Drop 内先释放 FluentObserver，再验证自身弱请求器失效并发 Closed 通知。worker 确认第一窗失效后，把共享 locale 改回英文、替换 catalog、再切回法文；第二窗必须继续实际呈现 `English → After-close English → After-close Français`，然后独立关闭。两窗最终完整 FrameStats 必须与各 observer 最后一份原始统计相等，GPU/software 后端分别核验。外部保留的两个 binding 仍可格式化，两个 requester 均失效。

`collect-native.py` 为未来独立 Windows 进程采样准备：复用现有 Win32 helper，验证同一 PID 的两个不同 HWND 同时可见，以及第一窗消失后第二窗仍可见；保存 stdout/stderr、所有观察和二进制身份。它独立解析 mounted label 序列和 idle callback 计数。每个 backend 各用一个进程，不执行 Windows 之外的实测。采样不证明物理扫描输出、像素参考或性能达标。

`base-identity.json` 保存开始时 HEAD `c15301520e0f234081c93a6382ed87810ce51578` 的 app manifest 和八份只读 API/helper 参考。根代理后续窗口 IDs 候选的新重复错误不会影响此样例正常的初始 ID 1/2。`freeze.py` 仅执行 owned rustfmt、格式检查、apply-check 和 Python/TOML 语法验证，再生成 proposal/manifest；只读 `verify.py` 验证冻结 artifacts。旧 Fluent、Dock、window-IDs 候选及正式 evidence 均未改变。

根代理应用后串行验证并记录每轮 raw/exit/source-before/source-after：

```powershell
cargo test --locked --offline -j1 -p apex-app --all-targets --all-features
cargo clippy --locked --offline -j1 -p apex-app --all-targets --all-features -- -D warnings
cargo build --locked --offline -j1 -p apex-app --features i18n-fluent --example fluent_multi_view
```

若使用已有 checks.json 结构（每项带 command、exit_code、source_unchanged；包含上述 example build），可以冻结后采样：

```powershell
python -B target/reference/cpui-fluent-multi-view-proposed/freeze-binary.py <checks目录> <新的冻结目录>
python -B target/reference/cpui-fluent-multi-view-proposed/collect-native.py <新的冻结目录> 1
```

`freeze-binary.py` 要求所有检查为零、全域源码 before/after 原字节相等、当前源仍匹配，然后复制 EXE 和 source.json，并记录 helper 哈希。采样目录采用独占新建方式，失败和旧记录保留。CLI 只接受一个 `--gpu` 或 `--software` 参数。此候选不更改用户两次连续超预算失败规则，九框架完整验收仍是 0/3。
