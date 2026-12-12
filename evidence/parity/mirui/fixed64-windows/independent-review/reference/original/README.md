# MirUI Fixed64 最小候选

本候选针对用户固定的截至 **2026-12-11** 官方稳定版本 `W-Mai/mirui v0.61.1`，commit `7fcb3b33cc083fdd9635b9a300d72854d3b7b624`，root tree `d835b67b9e7f4c04e57d9d65f86e259bdf55f252`。冻结 release 原响应记录发布时间 `2026-12-11T11:52:24Z`、非 draft、非 prerelease；本次没有重新移动 latest 基线、没有网络访问。原始 release/tag/commit 响应和选定完整源码均保留在 `upstream/`。

官方确实公开 `Fixed64`：`src/types/mod.rs:13` 导出 `fixed::{Fixed, Fixed64}`，`src/types/fixed.rs:568` 定义私有 `i64` 存储的 Q48.16 类型。该文件原始 SHA256 为 `6e303a2765ae50e5941b5ac33ca2073c6208cd3a3f673c06551a7cc55342548c`，Git blob SHA1 为 `acded418584430d04a87c9ff96c1994b69ab32eb`。选定五个官方文件逐字验证长度、SHA256 和 Git blob SHA1，commit 原对象重新计算匹配；本次未重复重建整个官方仓库 tree，完整固定源码身份沿用此前归档。本候选源码保留对应 MIT 版权和许可证声明。

`docs/ui-docs/` 的只读搜索没有 MirUI 命中，唯一 `Fixed64` 命中是 `projects-all.md:24116` 对 Qt `qGeomCalc` 的描述。原始搜索 stdout/stderr、退出码、文档身份和 Qt 上下文保存在 `docs/`，Qt 描述不作为 MirUI API 依据。真正的公开契约来自上面的冻结官方源。

`apex-fixed64.patch` 修改三个路径：`crates/apex-core/src/lib.rs` 仅增加模块与公共导出；新增 `src/fixed64.rs` 和 `tests/fixed64.rs`。`candidate/` 提供这三个最终 LF 文件，`base/` 保存真实 Apex 上下文。该目录不是独立 Rust workspace；实际编译需由根节点将三个文件接入现有 Apex workspace。没有写生产、Git 或已有 evidence；现有 `Fixed` 与 `fixed_point.rs` 原字节保持不变，补丁不包含这两个路径。

| 官方公开契约 | 候选行为与独立边界 |
|---|---|
| 17 个 inherent 方法、`ZERO/ONE`、原派生 traits、原算术 traits、双向 `From<Fixed>`、`Debug` | API 名称逐项比对；没有添加不存在的 `checked_ratio`、`MAX/MIN`、`From<i64>`、`Display`、`MulAssign/DivAssign` |
| `from_int`、普通除法的左移 | 在所有默认 profile 丢弃高位；`from_int(MAX)=-65536`；raw `+2^47 / ONE=-2^47`，`MAX / ONE=-1`，`MIN / ONE=0` |
| 普通加减、neg、abs、标量乘法及普通 fixed 乘法 | 直接 `i64` 运算；默认 debug 溢出 panic，默认 release wrap；raw `2^32` 自乘 debug panic / release 0，wide 为 `2^48` |
| ratio 与除法 | ratio 用 i128、向零截断，再检查最终范围；除零和有符号 `MIN/-1` 在 release 同样 panic；普通 fixed 除法检查的是移位后的分子 |
| `mul_wide/div_wide` | i128 中间量，最终 `as i64` 保留低 64 位；不饱和；`MAX.mul_wide(MAX)=-2^48` |
| `from_fixed/to_fixed` | 精确左移 8；窄化先算术右移 8，再 clamp 至 i32；raw `-1 -> -1`，`-257 -> -2`，端点之外饱和 |
| `sqrt/rsqrt` | sqrt 非正返回 0；正值精确 `isqrt(raw<<16)`；rsqrt 非正返回 MAX bits，否则普通 `ONE/sqrt`；MAX sqrt bits `777472127993` |
| f32 与 Debug | Rust f32 运算和饱和 cast；NaN -> 0；MAX 转 f32 精度丢失到 `2^47`；Debug 保留 `Fixed64(...)` |

sqrt 有意使用官方已有的精确整数 fallback。官方 std f64 快路径仅在 `candidate² <= n < (candidate+1)²` 成立时返回，因此输出与整数版本严格一致。候选没有性能等价或性能收益结论；raw `2^62-1` 的独立预期 `549755813887` 覆盖 float 候选越界的案例。

`tests/fixed64.rs` 有 **12 个 `#[test]` 源函数**，默认 debug 与默认 release 均激活 12 个；其中一个函数内部按 `cfg(debug_assertions)` 检查八个普通溢出操作，没有把互斥测试函数重复计数。另有 **1 个 compile_fail doctest 源案例**。测试以手写 literal 给出预期，未导入上游测试、未把运行同公式的候选代码当 oracle。Python 标准库对其中 **55 个数学常数**做独立校验，三路径补丁逐 hunk 重建与 LF rawfiles 一致，六个生产上下文文件与 owned base 原字节一致；两项 Python helper 均 exit 0，原 stdout/stderr/run JSON 位于 `checks/`。

**Rust 编译、Rust 测试、Clippy、rustfmt 均未运行。** 静态读取未发现确定语法或类型错误，Rust 1.96 workspace 满足 `u128::isqrt` 和 edition 2024 使用；实际类型检查及 `-D warnings` 仍交根节点执行。profile-aware 预期对应现有默认 debug/release 设置，使用自定义 `overflow-checks` 或 `debug-assertions` 时需要匹配的测试配置。Python exit 0 和生成的 Rust 测试均不增加实际功能覆盖或验收通过计数。

本阶段仅实现 Fixed64 公开纯 Rust 数值接口及其 sqrt/rsqrt。已通过的 Q24.8 Fixed 不变，其尚未实现的通用固定数学（map_range、map01、sqrt/rsqrt、三角函数、atan2 等）、crate-private kernels、矩阵/栅格消费者、native 宏 trap、MRVM、语言/编译器、live 协议仍待后续实现和执行验收。四项用户排除继续仅限裸机 MCU、NuttX、ESP32、MIRX 格式的专属功能；共享 no_std、资源、VM、语言及 live 功能仍在整体范围内。

根节点可基于 `proposal-identity.json` 校验当前 base 后进行审查和应用，再执行实际 debug/release 测试、doctest、Clippy 与格式检查。`verify-artifacts.py` 是只读本目录 manifest 验证器；`prepare.py` / `run-checks.py` 会写本候选目录，冻结后不要直接重跑覆盖。
