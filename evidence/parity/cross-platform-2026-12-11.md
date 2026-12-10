# 三平台对标冒烟补测 · 2026-12-11

在用户提供的两台 VMware 虚拟机上通过已固定的 SSH 主机密钥登录；只在各自的临时目录上传/构建，未修改虚拟机图形配置。两机均核对了 `git archive` 生成的 gzip tar，源码 `aa5319a496680c07d5f43764929b39bc56a842c3`，SHA-256 `1aa44375a3a969fb148376d55e055b21cbd83eb02eb9a12dbdba54d02c373f53`。Windows 此前的后端、空闲和 Galaxy 键鼠记录见[总台账](README.md)。

## Ubuntu：仅离屏通过

Ubuntu 26.04.1 LTS，Linux `7.0.0-44-generic` / x86-64，2 vCPU，内存 3,430,956 KiB。Rust `1.96.1 (31fca3adb 2026-06-26)`，Cargo `1.96.1`。无被测用户图形会话（观测到的是 GDM greeter），未验证原生窗口、实际 FPS、输入延迟或扫描输出。

```sh
# 对上述提交使用干净源码目录；从源码根执行。
CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo test --locked -p apex-runtime --lib --example galaxy
```

退出码 `0`。`apex-runtime` 库 **43 passed / 0 failed / 0 ignored**，Galaxy **1 passed / 0 failed / 0 ignored**（仅首个按钮离屏行为）。该版本早于 Enter/Space 时序修复和后续样例；不能用旧二进制替代验收。

## macOS：暂跳，未通过

macOS 26.7.3 (`25G342`)，Darwin `25.6.0` / x86-64，4 vCPU、8 GiB，CLT SDK 26.5。控制台为 `root`，目标用户无 `gui/$UID` 会话；测试 shell 中未发现可用 `rustc`／`cargo`。

同一归档上传并核对 SHA-256 后，`tar` 多个源文件（包括 `CHANGELOG.md`）报 `Write failed: Illegal byte sequence`。另试 ZIP（SHA-256 `ecb7b49491b7593ea6926f87449495a4108fe7ee088f50260cbb23a11c9d9c33`，退出 `50`）和无压缩 tar（SHA-256 `5716f3ff7fe877b69ebeec930b1b3b125dde4d6545f52a74e46f0cef9439b316`，关闭文件标志、ACL、扩展属性），仍不能可靠写入。对已校验归档内的相同文件用 Python 直接写入临时目录也报 `OSError: [Errno 92] Illegal byte sequence`；写小型 UTF-8 文件和 64 KiB 全零文件成功，磁盘显示约 55 GB 可用。**未确定根因**，不将其归结为磁盘已满或 GPU 不兼容。未运行 Apex 测试。恢复后先校验源码写入、工具链和图形会话，再跑功能及原生性能。
