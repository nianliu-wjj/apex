# apex-cli

Apex 桌面应用工程化命令行工具（`bin` + `lib` 混合形态，`src/main.rs` 只有 14 行薄装配）：提供项目脚手架、开发热重启快照、三平台打包、SHA-256/HMAC 清单签验、增量补丁更新器与性能预算回归门禁。

## 模块作用

`apex` 二进制把 `run_from_args` 解析出的 `Command` 交给 `run_command` 分派；所有实际逻辑都在库层单元中，便于测试与复用。

- **`apex init <name>`**：`init_project_with_apex_path` 生成 `Cargo.toml`、`src/main.rs`、`README.md`，可选 `--apex-path` 指向本地工作区改用 path 依赖。
- **`apex check` / `build`**：`run_cargo` 透传 `cargo check|build`，失败时返回 `CliError::InvalidArgs`。
- **`apex dev`**：`compute_workspace_fingerprint` 计算工作区内容指纹；`DevWatcher` 轮询变更，`SnapshotSession` 持久化 `AppSnapshot`。
- **`apex package --target macos|windows|linux`**：`package_app` 按 `TargetPlatform` 组装三平台目录。
- **`apex sign` / `verify` / `update`**：`signer.rs` 的纯 Rust SHA-256 + HMAC-SHA256 签验；`updater.rs` 的前后缀去重补丁、反降级与原子回滚。
- **`apex bench [--json]`**：`run_live_headless_bench` 跑真实无头场景，`evaluate_budget` 校验 `docs/APEX.md` §12.1 硬性预算。
- **`apex docs`**：`generate_catalog_docs` 输出 `components.md` 与 `index.html`。

`Command` 枚举实际接受 `init` / `check` / `build` / `dev` / `package` / `sign` / `verify` / `update` / `bench` / `docs` 与 `help`；早期文档提到的 `run` 与 `notarize` 子命令并不在分派表中，macOS 公证目前以 `release_ext::macos_notarize_staple_plan` 的库函数形式给出命令行计划，需要调用方自行执行。
- **库内扩展**：`release_ext.rs` 提供 RPM `.spec` / Arch `PKGBUILD` 描述符、`macos_notarize_staple_plan` 公证命令序列、`TransactionalUpdater` 与 `VerifiedDevReloader`；`trust.rs` 提供基于 `ed25519-dalek` 的 root→release 非对称信任链与持久撤销，与 HMAC 路径并存而不替换。

```mermaid
flowchart TD
    A["apex <subcommand>"] --> P{"parse_args"}
    P -- 未知/缺参 --> E["CliError::InvalidArgs"]
    P -- init --> S1["init_project_with_apex_path<br/>校验名称 → 建 src/ → 写 3 个文件"]
    P -- check/build --> S2["run_cargo<br/>透传 cargo status"]
    P -- dev --> S3["compute_workspace_fingerprint<br/>跳过 target/ 与 .git/ → SHA-256"]
    P -- package --> S4["package_app<br/>TargetPlatform 分支"]
    P -- sign/verify --> S5["KeyPair::from_seed → sign_manifest / verify_manifest"]
    P -- update --> S6["compute_delta → apply_verified_update → .tmp + rename"]
    P -- bench --> S7["run_live_headless_bench → evaluate_budget"]
    P -- docs --> S8["generate_catalog_docs → components.md + index.html"]
    S1 & S2 & S3 & S4 & S5 & S6 & S7 & S8 --> R["Result<String, CliError>"]
```

## 实现原理

**`init` 脚手架。** 先校验名称只含 ASCII 字母数字、`-`、`_`，再拒绝已存在的目标目录，因此失败不会留下半成品。`--apex-path` 会把路径分隔符归一化为 `/` 并生成 `apex-runtime = { path = ".../crates/apex-runtime", features = ["logging"] }` 与 `apex-log` 两条 path 依赖；否则写 `"0.1"` 版本依赖。`main.rs` 模板直接给出 `Reactive` + `ViewHost::new` + `run_view(..., Backend::Auto, ...)` 的最小可运行宿主。

**`package` 三平台布局。** 先把二进制完整读入内存再一次写出，避免源文件在中途被替换。macOS 生成 `<App>.app/Contents/{MacOS/<App>, Resources/, Info.plist}`，`Info.plist` 固定写入 `CFBundleName`/`CFBundleIdentifier`/`CFBundleVersion`/`CFBundleExecutable`/`NSHighResolutionCapable`，`--lsui-element` 追加 `LSUIElement=true`（隐藏 Dock 图标）；Windows 生成 `<App>-windows/{<App>.exe, installer.nsi, app.manifest}`，manifest 声明 `PerMonitorV2` DPI 感知；Linux 生成 `<App>.AppDir/{usr/bin/<App>, <App>.desktop, DEBIAN/control}`。`PackageOutput::files_created` 返回全部写出路径。

**`sign` / `verify` 的纯 Rust 密码学。** `sha256` 手写 FIPS 180-4：消息补 `0x80` 与 64 位大端比特长度到 64 字节块边界，展开 64 字消息表后跑 64 轮压缩，零 `unsafe`、零 C 依赖。`hmac_sha256` 按 RFC 2104 用 `0x36`/`0x5c` 双 pad，密钥超过 64 字节先哈希。签名载荷是 `"{version}|{artifact_sha256}|{key_id}"`，`KeyPair::from_seed` 用 `sha256(seed)` 派生 32 字节密钥。`verify_manifest` 先比对 `key_id`，再重算签名与摘要，两处都用 `constant_time_eq` 的累积 XOR 比较，避免按字节提前返回泄露差异位置。

**增量更新器。** `compute_delta` 先求最长公共前缀，再在剩余区间求最长公共后缀，只保留中间新增字节，`DeltaPatch` 同时记录新旧 SHA-256。`apply` 先验证已安装二进制的摘要等于 `base_sha256`、再检查 `common_prefix + common_suffix <= base.len()`，拼接后校验 `target_sha256`，任一不符即 `CliError::UpdateRejected` 并保证不写出半成品。`apply_verified_update` 先用 `is_newer_semver` 拒绝降级（允许 `v` 前缀），再应用补丁，最后才验证清单签名；CLI 把结果写入 `.update.tmp` 后 `rename`，用同目录原子替换落地。

**`DevWatcher` 与 `AppSnapshot`。** `poll_changed` 对每个路径调用 `fs::metadata().modified()`，与 `BTreeMap<PathBuf, SystemTime>` 中上次时间戳比较：首次扫描只建立基线并返回空列表，之后仅当时间戳真正变化才返回该路径，因此不做 OS 特定 inotify/FSEvents 绑定。`compute_workspace_fingerprint` 递归收集文件、跳过 `target` 与 `.git`，按路径排序后把「相对路径 + NUL + 内容 + NUL」依次喂给 SHA-256，得到与遍历顺序无关的内容指纹。`SnapshotSession::save` 写同目录 `.snapshot.tmp` 再 `rename`，断电不会留下半写文件；`load` 在文件不存在时返回 `Ok(None)`，存在但解码失败则报错而不是静默丢弃。

**性能门禁。** `run_live_headless_bench` 用 `HeadlessWindow` 构建 256 张卡片 + 共享字形图集，采样 40 次绘制清单收集时间取 p50/p99，再测 24 次 10 万行虚拟列表滚动，并统计整形/字形缓存命中率。`evaluate_budget` 对每项做区间校验：空闲帧数必须为 0，1080p p50 ≤ 8 ms、p99 ≤ 16 ms 且 p99 ≥ p50，10 万行滚动 ≤ 10 ms，批次 1..=20，命中率 ≥ 0.85 / 0.90，hello 二进制 ≤ 8 MiB；`NaN`、负值与非有限值一律判失败，`BudgetViolation` 记录指标名、实测值与阈值。

## 快速使用

```sh
cargo run -p apex-cli -- --help
cargo run -p apex-cli -- init my-app
cargo run -p apex-cli -- package --target linux --name my-app --version 0.1.0 --bin target/release/my-app --out dist
cargo run -p apex-cli -- bench --json
```

## 测试验证

```sh
cargo test -p apex-cli --all-targets --all-features
cargo clippy -p apex-cli --all-targets --all-features -- -D warnings
```
