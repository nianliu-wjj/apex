# Floem 默认 ICO：待应用的 Apex 单项补丁

2026-12-11；只在 target 准备，未修改生产代码、Cargo 或锁文件，未编译/运行 Rust 测试，也未执行 UI 目标。本项不代表全部图片格式、完整 Floem 或性能已达标。

固定 Floem 0.2.0 `574638db95a4cf898f6156fa1db375de7a1d49c3` 的 `Cargo.toml:94` 默认包含 `image-ico`，`src/views/img.rs:91` 走 `image::load_from_memory`。当前 Apex 的 bitmap 白名单、animated 静态分支和默认 AssetScope 扩展名都拒绝 ICO。本补丁连接这三个入口，继续使用已有 `image = 0.25.10`，只增加 `ico` feature；该 feature 复用 crate 内部的 BMP/PNG 解码器，不在 Apex 添加 ICO parser，也不接受独立 BMP 输入。

已安装 `image-0.25.10.crate` 为 **303,647 B**，SHA-256 `85ab80394333c02fe689eaf900ab500fbd0c2213da414687ebf995a65d5a6104` 与当前 `Cargo.lock` 的包 checksum 相同。已逐字节核对五个使用的已安装源码文件与该锁定 crate。身份见 `proposal-identity.json`；没有执行上游代码或下载依赖。

`ico-code.patch` 包含七个现有文件的最小改动和新的 `tests/ico.rs`。现有文件须应用文本补丁，不能用完整候选文件覆盖并行开发后的源码。三个二进制夹具独立保存在 `files/crates/apex-assets/tests/fixtures/`，需同时复制到对应生产 tests/fixtures 路径，文本 patch 不包含它们：

| 文件 | 字节 | 用途 |
| --- | ---: | --- |
| `swatch-png.ico` | 102 | 2×2 PNG 条目，透明/半透明/不透明与完整 RGBA |
| `swatch-dib.ico` | 86 | 2×2、32bpp、底向上 DIB、双倍 height 和 AND mask；与 PNG 的 RGBA 相同 |
| `oversized-png.ico` | 118 | 故意让内嵌 PNG 为 4097×1，触发实际 image decoder 轴预算；不是正常尺寸 ICO |

夹具由 `generate-fixtures.py` 使用 Python 标准库 struct/zlib 独立生成，未调用待测 image 的编码器。`fixture-identity.json` 固定完整字节、SHA-256 和预期 RGBA。新测试覆盖 bitmap 与 animated 静态入口一致性、单帧/零延迟/一次循环契约、实际软件绘制、PNG/DIB 损坏和目录尺寸不匹配、内嵌轴限制。原有 encoded-length、坏输入、非支持 BMP、动画帧/内存与异步队列测试继续适用；`AsyncImageDecoder` 直接走 `decode_animated`，因此不增加重复 worker。

现有 32 MiB 编码限制、4096 单轴、256 MiB reader 分配、animated 的既有边界和 AssetScope 大小/像素预算均保留。静态 ICO 包装为已有 `AnimatedBitmap::static_frame`，不作为动画播放。SVG 和其他十四项可选 codec 仍须独立实现/验收，不因 ICO 接入而计为通过。

只读候选检查：

```powershell
python -B target/reference/floem-inventory-proposed/ico-proposal/audit-proposal.py
```

它核对当前基线、候选/夹具/锁定 image 源码身份并执行 `git apply --check`，不应用 patch。候选基线保留 raw 字节/hash，并按 LF 规范化身份检查，仅兼容 Git checkout 的 CRLF 转换；真实源文本变化仍失败。该兼容不更新已经归档的 Floem 全仓/源定位快照或旧 logs。root 应在生产应用后执行 `cargo test -p apex-assets --all-targets --offline`、相应 Clippy，以及保留 Image 视图的软件/GPU 原生显示验证。当前只完成静态检查，Rust 回归、GPU/原生显示和跨系统测试尚未执行。
