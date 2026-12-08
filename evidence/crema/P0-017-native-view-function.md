# P0-017 · NativeView · 功能

ID: L1/NativeView/function

实现: `crates/apex-runtime/src/native_view.rs:19,27,33,65,87,105,138,190,217,238`（具名 slot、适配器生命周期、边界/缩放和降级、Win32 WebView2 子窗口）；`crates/apex-runtime/src/view.rs:244,454`（完成布局后同步原生几何）；`crates/apex-runtime/src/lib.rs:95–97`（公开 API）。

已读：组件 CSV `NativeView` 行、`D:/Crema/docs/crema/CREMA-PARITY.md:123,341,560`、只读 `parity/platform-scope.md:133–139,165`；Apex `docs/apex/GAP-ANALYSIS.md:599–617`、`apex-scene/src/shadow.rs:390–511`、`ViewHost`/`ViewObserver`、`Ui` 模态/裁剪边界和窗口句柄。Apex 的原生子窗口未纳入场景合成器；不以 Crema 的 AWT 实现或规格作为本侧证据。

2026-12-09，Windows 11 x86-64 25H2 build 26300.7760，Rust 1.96.1 MSVC，活动控制台 144 DPI；GPU 配置为 RTX 4060 Laptop、驱动 32.0.16.1656；系统 WebView2 158.0.4370.61，适配器 wry 0.58.2。Apex 仓库根目录：

```powershell
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
cargo fmt --all --check
cargo test --locked -j 2 -p apex-runtime --lib --test accessibility --all-features --no-fail-fast
cargo tree --locked -e normal -p apex-workbench
cargo build --locked -j 1 -p apex-runtime --example native_view --all-features
python -B -X utf8 -u scripts/check-native-view-windows.py target/debug/examples/native_view.exe
python -B -X utf8 -u scripts/check-native-view-windows.py target/debug/examples/native_view.exe --gpu
```

复现: 上述桌面探针仅操作测试进程创建的窗口；`scripts/check-native-view-windows.py:37–108` 断言 Win32 父子关系、物理矩形、可见性、句柄销毁和重挂载。日志 `target/crema-parity/P0-017-{fmt,runtime-tests,default-tree,build-desktop,native-software,native-gpu}-windows.log`。

结果: 41 项 runtime 单元测试、20 项 AccessKit 集成测试均通过，0 失败、0 跳过；格式通过。Windows 软件和强制 Apex GPU 分别通过原生挂载和故障降级，两组桌面探针均退出 0；两组均实测到 144 DPI。默认工作台普通依赖树未链接 Wry/WebView2。

工作区回归首先发现 `NativePlacement` 两个公开字段不符合架构约束；已保留只读 `bounds()`/`scale_factor()` 访问器。`cargo test --locked -j 2 -p apex-macros --test workspace_no_pub_fields workspace_crates_have_zero_external_pub_struct_fields -- --exact --nocapture` 复跑 1 项通过；以上 61 项 runtime/AccessKit 用例、软件/GPU 两组桌面探针复跑通过。详见 `target/crema-parity/P0-017-{architecture,runtime,build,native-software,native-gpu}-recheck-windows.log`。

| 能力 / 场景 | 本侧观察 |
| --- | --- |
| Windows + `native-webview` + 系统 WebView2；Apex 软件或强制 GPU | 真 `WRY_WEBVIEW` 直属子窗口，初始 12 lp、扩宽后 24 lp 的位置及 224×88 lp 大小均以 `GetWindowRect`/`ClientToScreen` 按 DPI 核对。移动不重建；裁剪时隐藏但保留；恢复仍是同一 HWND；卸载时 `IsWindow=false`，重新挂载后恢复显示。 |
| 构造适配器被注入失败（同一桌面环境，两种 Apex 后端） | `Unavailable`，无 `WRY_WEBVIEW`，不以 fallback 充作原生。 |
| 无原生子视图或失败、按布局被裁剪、Apex 进入模态 | `native_view_keeps_named_interactive_fallback_until_child_is_shown` (`native_view.rs:270`) 核对可操作 fallback、具名 AccessKit Group、原生可见时不重复挂载和无待办；`native_view_does_not_cover_modal_or_accept_invalid_scale` (`native_view.rs:314`) 核对遮挡、恢复及拒绝非法缩放。 |
| 其它 OS / 未启用可选 Windows 适配器 | 通用 `NativeChild` 接口和 Apex fallback；无内建适配器的系统不宣称原生支持。未实测 macOS、Linux、iOS、Android。 |

只回写功能格。真实缺失系统 WebView2 的机器、切换屏幕 DPI、子窗口内输入/焦点/IME、与透明浮层的任意交叠、GPU 和软件像素一致性未在此批验收；不计 L1 其它四维、L3 或 L4，也不作为四主题黄金图或性能门禁。
