# Windows ICO 解码核心阶段（2026-12-11）

本阶段将 ICO 接入 Apex 的 `decode_bitmap`、`decode_animated` 静态入口及默认 AssetScope 扩展名白名单。继续使用锁定的 `image 0.25.10`，仅增加 `ico` feature，由该依赖内部 BMP/PNG 解码器读取 ICO 条目；Apex 没有新增 ICO parser，独立 BMP 输入仍不在解码白名单内。

这补齐冻结 Floem 0.2.0 `574638db95a4cf898f6156fa1db375de7a1d49c3` 中默认启用 `image-ico`、Image 视图使用 `image::load_from_memory` 的解码核心能力。`upstream/` 保存原已冻结的两个源码定位及身份，不重新抓取或刷新旧 Floem 仓库证据。尚未验收完整 Image 组件、原生/GPU 显示、其他 codec 或全部 Floem 功能及性能。

## 最终实际检查

`raw/round-002/` 的三个命令全部退出 0，源码前后字典相等，包含 **673 个历史源码路径**。assets 的所有目标/所有特性测试实际为 **17 passed、0 failed、0 ignored，8 个测试程序**，包括 3 个 ICO 测试。原始参数和退出结果在各轮 `checks.json`，`.txt` 是执行器直接保存的 stdout/stderr 合并流。

```powershell
cargo test --locked --offline -j1 -p apex-assets --all-targets --all-features
cargo clippy --locked --offline -j1 -p apex-assets --all-targets --all-features -- -D warnings
```

第三个命令为 `rustfmt --edition 2024 --check --config skip_children=true` 加六个所属 Rust 文件，完整参数见 `raw/round-002/checks.json`。本次归档没有运行这些命令。

ICO 测试对独立生成的 PNG/DIB 两种 ICO 检查完整 2×2 RGBA、透明/半透明/不透明、统一 sRGB 格式、单帧/零延迟/一次循环及软件 framebuffer 合成。损坏测试覆盖 PNG/DIB 截断、目录宽度与内嵌 PNG 不一致；超轴 fixture 在两个静态入口均返回真实 `image::ImageError::Limits`。其他既有 encoded 长度、坏输入、动画帧/内存、异步队列和安全 scope 测试也保留通过结果。

软件 framebuffer 是测试进程内光栅结果，没有创建原生 UI 窗口；不能据此声明软件原生窗口或 GPU 纹理显示已验证。

## 首次失败与修复

`raw/round-001/` 保存第一次真实测试失败：`ico.rs:32` 使用 `assert_eq!` 比较两个分别解码的 Bitmap，输出显示二者尺寸/格式相同，但 Bitmap 的 `PartialEq` 使用 `Arc::ptr_eq` 身份判断。该轮测试退出 101，执行器随后停止，没有执行该轮 Clippy/格式命令。已执行的五个测试程序共 11 passed、1 failed。

最终测试改为分别比较 poster 与 bitmap 的尺寸、格式和完整像素字节，另保留 `frame_at` 返回同一静态帧的相等判断。成功的第二轮确认像素与帧合同；首次失败日志本身没有打印完整像素，不把其调试输出当成独立像素相等证明。`support/bitmap.rs` 保存与第二轮历史快照身份一致的 Bitmap 相等实现。

原候选到最终版本的文本变更只涉及 `crates/apex-assets/tests/ico.rs`。`initial-to-final.patch` 展示该测试断言修复，未以修测试为由修改解码实现。全部首次失败日志、前后源码字典和原始候选保持独立身份。

## 补丁和源码身份

`initial-proposal/` 原样保存七个现有文件与新增测试的候选、原始文本补丁、三份 fixture、独立生成器、fixture/依赖身份、原审阅结果及 artifact-lock。其 README/verification 中“待应用、未编译”的状态是历史候选状态，不能替代本阶段成功记录。

`final.patch` 从 `6e11f96` 提交的七个原文件生成最终八文本路径变更；该 Git 基线的完整 LF 规范化内容严格等于原捕获的 baseline LF 身份。原 baseline 的 raw 字节/hash 同样保留在初始身份文件中，但部分原文件曾为 CRLF，不能把 Git 的 LF 副本称作当时的 raw 副本。`base/lf/`、`source/raw/`、`source/lf/` 和 `source-manifest.json` 明确区分这些身份。

最终所属范围为 **8 个文本文件 + 3 个二进制 fixture**。三份 fixture 独立运输，文本 patch 不包含它们。两份补丁的 `git apply --check --reverse --whitespace=error-all` 对实际最终生产目录均退出 0，保存参数和分离 stdout/stderr 在 `patch-validation/`；这是只读检查，没有应用或撤销补丁。

第二轮的 673 路径字典覆盖七个所属 `.rs/.toml` 文本文件，所属 README 不在该筛选内，二进制 fixture 也另行由原 runner 在每轮开始前逐字节与原夹具比较。归档将 README 和 fixture 的实际身份独立保存，不补造历史全仓快照条目。后续 root 修改应用 instrumentation 时，只读 verifier 不再读取全部当前源码与历史字典比较；它仅复核历史字典自洽、所属十一路径及 Cargo.lock。

## 独立 fixture 与锁定依赖

| fixture | 字节 | 独立输入 |
| --- | ---: | --- |
| swatch-png.ico | 102 | 2×2 RGBA PNG 条目：红 alpha128、绿、蓝、黄 alpha0 |
| swatch-dib.ico | 86 | 2×2 底向上 32bpp DIB、双倍 height4、右下 AND mask；同一 RGBA |
| oversized-png.ico | 118 | 故意内嵌 4097×1 PNG、目录宽度 0 表示 256；超轴 mutant |

原 `generate-fixtures.py` 仅用 Python 标准库 struct/zlib，未调用待测 image 编码器或解码器。完整预期 RGBA 为 `[255,0,0,128, 0,255,0,255, 0,0,255,255, 255,255,0,0]`。生成器和原 fixture manifest 均保存，归档只复制现成原字节；默认 verifier 不执行会写文件的原生成器。

`dependency/image-0.25.10.crate` 是已安装缓存中的锁定发布包，**303,647 字节**，SHA-256 `85ab80394333c02fe689eaf900ab500fbd0c2213da414687ebf995a65d5a6104`，等于当前 Cargo.lock 的 image package checksum。`dependency/source/` 保存五个实际使用的安装源码：Cargo.toml、ICO decoder/encoder、BMP decoder、ImageReader；逐字节与该 crate 成员相等。许可证和 `.cargo_vcs_info.json` 同样保存并匹配包成员。

Cargo.lock 未引入或更新包：其保存的执行 raw SHA 对应第二轮字典，完整 LF 内容等于基线提交。`dependency/identity.json` 保存包条目、源码成员、checksum 和锁文件身份。本阶段不下载依赖、不执行上游脚本，也不更改依赖版本。

## 保留的预算与范围

已有编码上限 32MiB、单轴 4096、ImageReader 最大分配 256MiB 保留。既有动画上限为 256 帧与 128MiB；ICO 走 `AnimatedBitmap::static_frame`，不作为动画播放。默认 AssetScope 仍限制文件 20MiB、解码像素 4,000,000，加入 `.ico` 不放宽路径、扩展名或大小边界。异步解码继续复用 `decode_animated`，未增加重复 worker。

这些是代码边界及相关回归测试的结果，不能提升为对任意输入的无 OOM 证明。EXIF/ICC、SVG 与其他可选格式、完整 Image 视图的交互/布局/缓存、原生/GPU 显示、macOS/Linux、物理扫描输出及 120/144/165/180Hz 严格连续掉帧仍需独立验收。此阶段不表示全部 Floem 或九框架/组件生态覆盖完成。

## 只读复核

```powershell
python -B evidence/parity/floem/ico-windows/verify.py
python -B evidence/parity/floem/ico-windows/verify.py --storage index --source index
python -B evidence/parity/floem/ico-windows/verify.py --storage head --source head
```

默认只读正式工作树证据与所属十一路径、Cargo.lock，不写文件、不重采、不执行 Cargo/native、旧候选 audit 或 fixture 生成器。它核对完整 manifest 自身字节、精确文件 membership、原始 artifact-lock、历史两轮退出和源码自洽、所属文本 LF/fixture 原字节、补丁关联、独立 fixture 结构与像素、锁定依赖成员及包 checksum。

`--storage` 从工作树、Git index 或 HEAD 读取整个证据目录与实际 blob；`--source` 独立选择十一生产路径及 Cargo.lock 来源。stage/commit 前缺失的新文件会明确失败。生成 helper 位于 `target/reference/ico-formal-integration/`，与原冻结候选分离。本目录不改旧 Floem 证据、生产、Cargo 或主 README，也不提交 EXE。
