# Windows 多窗口 ViewHost 阶段记录（2026-12-11）

本阶段补齐原生多窗口的独立 ViewHost、输入、观察者、弱帧请求器及窗口级关闭。Windows 上两个渲染后端均通过实际动态开窗、工作线程唤醒、关闭第一窗后第二窗继续，以及动态初始化、帧回调、关闭队列满三类错误的返回与资源释放检查。这里记录功能结果，尚未完成九个框架和全部生态的完整验收。

## 最终验证

`raw/round-005/` 的四个命令全部退出 0。每个命令前后的源码字典相等，包含 672 个 `.rs`、`.wgsl`、`.toml`、Cargo 清单及锁文件；该字典与 `frozen/source.json` 相等。十个所属生产文件的原始字节对应这份最终测试快照，另保存 LF 规范化版本以支持 Git 换行规范化后的复核。

| crate | 通过 | 忽略 | 失败 | 测试程序数 |
| --- | ---: | ---: | ---: | ---: |
| apex-platform | 27 | 2 | 0 | 6 |
| apex-runtime | 197 | 0 | 0 | 57 |
| 合计 | 224 | 2 | 0 | 63 |

忽略项是 Windows 原生剪贴板往返测试与需要桌面会话的隐藏窗口测试，具体名称和原因保存在 `test-summary.json`。忽略项没有计入通过数；下述独立可见窗口运行亦不替代剪贴板测试。

复跑测试的原始参数保存在各轮 `checks.json`：

```powershell
cargo test --locked --offline -j1 -p apex-platform -p apex-runtime --all-targets --all-features
cargo clippy --locked --offline -j1 -p apex-platform -p apex-runtime --all-targets --all-features -- -D warnings
cargo build --locked --offline -j1 -p apex-runtime --example multi_view --example multi_view_failure
```

第四个命令为 `rustfmt --edition 2024 --check --config skip_children=true` 加十个所属路径，完整参数见 `raw/round-005/checks.json`。本次归档没有执行这些命令。测试与 Clippy 的 `.txt` 是执行器直接保存的 stdout/stderr 合并流，不冒称两个独立流。

## 失败与最终源码

五轮日志与每轮源码快照均完整保留。前四轮测试退出 0，Clippy 退出 101，执行器随后停止该轮；第五轮才同时包含最终测试、Clippy、构建和格式检查的成功记录。

| 轮次 | 实际失败 | 原始位置 |
| --- | --- | --- |
| 001 | `type_complexity` | `view.rs:391` |
| 002 | `let_and_return` | `view.rs:551` |
| 003 | `int_plus_one` | `examples/multi_view.rs:327` |
| 004 | 测试中的 `panic` lint | `view.rs:580` |

`initial-proposal/` 保存最初十路径候选、八路径原始基线、LF 补丁基线、准备与审阅脚本、静态检查、初始补丁及其身份。该目录的 README 和 JSON 是历史记录，其中“未应用、未编译”的状态只描述当时的候选。它们不能代表本阶段最终源码。

`final.patch` 从保存的初始 LF 基线生成最终十路径变更，两个原本不存在的示例以新增文件呈现。`initial-to-final.patch` 单独展示原候选到最终版本的修正，仅涉及 `examples/multi_view.rs` 和 `src/view.rs`。两份补丁均由保存的文本生成，不应用生产目录。`source-manifest.json` 保存最终十路径 raw/LF 字节数及 SHA-256；`source/raw/` 和 `source/lf/` 分别保存对应源码。

两份补丁对实际最终生产源码的 `git apply --check --reverse --whitespace=error-all` 均退出 0，原始 stdout/stderr 与参数保存在 `patch-validation/`。该命令仅检查，不应用或撤销补丁；只读 verifier 检查已有结果和补丁内容，不重新执行它。

## 八次实际原生运行

`native/` 保存八个独立 Windows 进程的原始 stdout、stderr、结果 JSON 与汇总。每次均退出 0、未超时、通过示例断言，且 Win32 `EnumWindows` 实际记录到同一所属 PID 的两个不同可见 HWND、正客户端尺寸和 DPI 144。生命周期两窗客户端均为 320×160，失败检查两窗均为 280×140；这些是 collector 返回的原始尺寸，不另行转换为逻辑尺寸。

| 后端 | 模式 | 实际 PID | 两个 HWND | stdout 中 Present 行数 |
| --- | --- | ---: | --- | ---: |
| GPU | lifecycle | 6576 | 199262、133724 | 6 |
| GPU | ready | 3252 | 199282、264798 | 无计数输出 |
| GPU | frame | 10516 | 395856、395880 | 无计数输出 |
| GPU | close-queue | 37640 | 395860、526964 | 无计数输出 |
| Software | lifecycle | 4664 | 395868、395890 | 6 |
| Software | ready | 37696 | 526932、461404 | 无计数输出 |
| Software | frame | 2268 | 658024、723572 | 无计数输出 |
| Software | close-queue | 5552 | 592498、658014 | 无计数输出 |

两个生命周期运行各记录 6 次 Present：每窗最终 `frames=3`，GPU 运行每窗 `gpu=3`，Software 每窗 `gpu=0`。第一窗在视觉 label 未再次改变时请求本窗关闭，第二窗随后更新到 stage 2、呈现并关闭；保留的弱请求器在关闭后不再接受请求。**两个后端的第一窗均记录了同一 `stage 1` label 的第三次 Present**，因此本记录不能独立证明 Software `Draw::Idle` 分支确实执行，也不能证明零重复呈现。该关闭分支的正确性仍有共享实现的静态审阅和测试支持，其证据范围与实际生命周期日志分别说明。

三类失败示例验证首次 `DuplicateKey` 或 `DispatchError::Full` 返回、两个观察者已 drop、所有保留的弱请求器关闭。六个失败运行各自通过了第一窗至少呈现一次的断言，但没有打印每窗最终帧计数；其精确呈现总数未知。两组 lifecycle 的 12 条 Present 是明确日志总数，不能把其余六组的未输出计数解释为零次呈现。

原 collector 对 lifecycle 要求观察到两个指定标题，对失败模式仅要求第一窗标题；本次原始观察记录实际在全部八组都看到了两个不同窗口。`samples` 与 `first_ms/last_ms` 是约 10ms 轮询窗口枚举的观察记录，不是显示帧间隔或帧率数据。示例 stdout 中的 `idle-local-close` 字样按原样保存，不提升上述结论。

`frozen/binary.json` 保存两个执行产物的 SHA-256、字节数、构建参数、Windows/CPU 信息和执行阶段的 HEAD；`frozen/source.json` 保存对应源码身份。EXE 留在 `target/reference/windows-2026-12-11-multi-view/`，本目录不复制或提交 EXE。这是 debug 示例功能采样，`release_size_acceptance=false`。执行时工作树含本阶段变更，冻结 HEAD 自身不代表最终十路径内容，必须使用 raw/LF 源码清单复核。

原采集脚本保存在 `initial-proposal/collect-native.py`，复跑时需从仓库根目录执行并使用其要求的冻结 target 产物。其导入的 Win32 辅助脚本保存在 `collector-support/`；身份文件说明它是归档时只读副本，并记录是否与冻结 HEAD 字节一致。没有独立的执行时辅助脚本快照，不能据副本补造该快照。

## 只读复核

默认 verifier 仅读文件和 Git 对象，不写文件、重采证据、运行 Cargo 或启动原生/浏览器进程。它验证 `manifest.sha256` 指向的完整 manifest 字节、全部归档文件的原始字节数和 SHA-256、精确文件清单、672 路径历史快照关联、各轮实际退出结果、八组窗口记录与十个生产路径的 LF 身份。

```powershell
python -B evidence/validation/windows-2026-12-11-multi-view/verify.py
python -B evidence/validation/windows-2026-12-11-multi-view/verify.py --storage index --source index
python -B evidence/validation/windows-2026-12-11-multi-view/verify.py --storage head --source head
```

`--storage` 选择工作树、Git index 或 HEAD 中的整个证据目录（包括 manifest 字节）；`--source` 独立选择十路径生产源码来源。后两条仅在相应证据和最终源码已 stage/commit 后可通过；缺失或仍是初始源码会明确失败。验证不固定“当前 HEAD 必须等于采样 HEAD”，因此后续证据提交不会使历史源码身份失效。源码比较只规范化 CRLF 为 LF；所有 raw 日志、JSON、补丁及原始源码由局部 `.gitattributes` 保留原始字节。

`prepare-archive.py` 是显式归档生成器，仅复制现存记录、保存十路径源码并生成补丁、统计和 manifest；它不执行 Cargo/native/browser。不要把运行生成器当作只读复核。后续新增记录需先保留原始身份，再显式更新 manifest。

## 尚未验收的范围

本阶段没有实际覆盖逻辑 ID 耗尽、操作系统创建窗口失败、原生遮挡/最小化后的恢复、macOS/Linux 运行、两个真实 Fluent 共享状态窗口、像素参考或物理显示。空 initial 的不创建事件循环行为、关闭后弱请求器、最终 stats 保留等由源码测试覆盖，不能代替上述真实场景。

120/144/165/180Hz 的严格连续掉帧要求、GPU 原生提交间隔及物理扫描输出均未在这八组功能运行中验收；不得依据示例的单次纳秒计时宣布帧率达标。当前 runtime 下的 Apex App 回归 round-004 和四组 Fluent native-003 已独立通过，记录在 [app-current/README.md](app-current/README.md)，其 672 路径冻结源码与本阶段相同；它们仍未覆盖真实 Fluent 共享状态双窗口。旧 Fluent 归档没有刷新。Watermark 的三十组真实 Naive 浏览器参考保留在原 target/output，另阶段归档。
