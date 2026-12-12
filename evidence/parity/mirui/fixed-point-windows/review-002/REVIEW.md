# MirUI Fixed 独立只读审查：修订 002

此前把 `Option<Self>` 直接视为带类型级 `must_use` 并据此删属性的判断错误，已撤回。经 root 允许，本轮以纯 HTTP 读取官方 Rust 1.96.1 的 `core/option.rs`，HTTP 200、99,902 原始字节，SHA256 `b5800ef3c6efda2a7685d66db83833e458025131a0a8fba6c9ddd3c025f1ec90`；enum 位于 600 行，591–599 的属性没有类型级 `must_use`。原字节、headers 与命令结果保存在 `revision-002/official-source/`。实际 Clippy 未由本审查运行，不能把先前关于新增或 base 的 double_must_use 说法视为诊断。本修订完整恢复 checked_ratio 的原属性。旧 `README.md`、`corrections/` 及独立 lint 初稿保留原字节，均属已被本文件替代的历史记录。

四路径提案符合冻结 MirUI v0.61.1 的 Q24.8 基础普通 Rust 数值契约，未发现本阶段公式或类型接线的实质偏差。原补丁对当前局部基准可精确重建；修订 002 可补齐每个默认 profile 的 9 个集成测试，root 将执行实际编译、格式、Clippy 和 debug/release 行为验收。本次仅审读与纯数据核验，所有 Rust 执行状态均为 `not_run`。

本次写入范围只有 `target/reference/mirui-fixed-root-review/`。生产源码、Git、正式 evidence、原候选目录均未修改。未调用 Cargo、rustc、rustfmt、Clippy、Git、浏览器或上游/native 程序；Python 只读取文本和原始字节、计算身份及重建补丁。候选脚本只作语法解析和源码审读，没有运行它们。

候选 `artifact-manifest.json` 的 SHA256(raw) 为 `1da32b31f79e57044842515267a1bb4bfa97705da6e4cd94a5d264dfd329ac87`。其 35 项 artifact 的长度及 raw/LF SHA256 全部相符；目录共 36 个文件，仅清单自身按约定排除，无漏列、多列或重名。原补丁为 14,878 字节，SHA256(raw/LF) 为 `97eadda3d5e6a5d1145f2cfd4bfc84a5abc2194c7234d44d49a5efe876fe7964`。候选全部原始字节保存在 `inputs/candidate/`，独立核验结果在 `checks/candidate-manifest.json`。

冻结官方源 3,323 个文件、39,675,511 字节的长度、SHA256、Git blob SHA1 和 LF 身份全部匹配。按文件 mode/name/blob 重建的 root tree 为 `d835b67b9e7f4c04e57d9d65f86e259bdf55f252`；按 `official-commit.raw` 重算的 commit 为 `7fcb3b33cc083fdd9635b9a300d72854d3b7b624`。9 份选定源副本与原冻结目录全字节一致。保存的官方 release metadata 标记 v0.61.1 为非 draft、非 prerelease，发布于 2026-12-11 11:52:24 UTC，观察于 2026-12-11 15:37:15 UTC，cutoff 为 2026-12-12 00:00:00 UTC；本次核对该冻结身份，没有重新联网确认当前 latest。完整每文件核验在 `checks/upstream-identity.json`。

| 审查项 | 结论及依据 |
|---|---|
| 四路径及可应用性 | `lib.rs` 导入并根导出 `Fixed`；`geometry.rs` 给既有 `Point` 增加 `from_fixed`；新建 `fixed.rs` 和集成测试。逐 hunk 精确重建全部四份候选。三个现有基准 raw 未漂移，Getter 宏副本未漂移，两处新增路径仍不存在。这里的“可应用”只表示文本基准相符，不是编译或行为验收。 |
| 私有表示和基础 API | `Fixed(i32)` 保持私有，6 个常量、18 个固有方法及基础 trait 实现与原源 `src/types/fixed.rs:32–172,376–545` 一致。`FRAC_BITS` 从 i32 改为 u32 只改变移位右操作数类型，常量仍为 8。 |
| 比例与窄化 | i64 缩放比例截向零，零分母和越界有原契约中的 None/assert 行为。Fixed 乘法先保留 i64 完整乘积，再算术右移；Fixed 除法使用 i64 左移和截向零除法；窄化保留低 32 位。未擅自改为饱和。 |
| 舍入与溢出 | to_int/floor 向下，trunc_to_int 截向零，fract 非负，round 的半值向正无穷；MIN 截整中间取负、MAX round/ceil 的中间加法保持原源码的 checked panic/unchecked wrap。整数除法 MIN/-1 与除零仍会 panic。 |
| 浮点与比较 | from_f32 保持乘 256 后 Rust cast 的截断/饱和/NaN 语义；to_f32 的大值精度损失保持原契约。两向 i32 比较都在 i64 缩放后比较，不把极值整数先窄化。 |
| Point 桥接 | i32 全范围可精确转为 f64，除以 256 仍精确；复用现有 Rect 的 f64 比较和半开命中。Point 仍为 f64、Rect 仍为 f32，不能推广成全 UI/布局/绘制链的定点验收。 |
| Rust 静态审读 | 闭包数组显式为 fn 指针，Getter 的 &f64 已在断言中解引用，测试返回 Result 的终止类型可用；const 浮点内建运算与转换对 Rust 1.96 无已知旧版限制。未发现明显语法/类型接线错误，实际 typecheck 未运行。 |
| Clippy 复核 | checked_ratio 的原 `#[must_use]` 保留；已读取的官方 Option enum 没有类型级 `must_use`，不支持先前的 double_must_use 假设。此前对 base 的同类推断一并撤回。其余 lint 仍待 root 实际执行，不能声称已通过或已报错。 |
| 其它 Clippy/格式风险 | Mul/Div 为组合算术及移位，不能只据移位断言 `suspicious_arithmetic_impl` 已触发；没有加无依据 allow。assert/catch_unwind/隐式溢出不是直接 panic! 使用。原稿 12 个单行 trait 方法与 abs 分支有标准 rustfmt 展开风险；已作手工整理，完整 rustfmt/Clippy 仍未执行。 |
| 阶段边界 | Fixed64、Display、高级 math、MRVM/native trap 绑定和 livewire 不在本次已实现内容中。它们仍属后续范围，未以本阶段补丁认定完成。 |

原测试文件确有 9 个 `#[test]` 函数，其中两项由 `debug_assertions` 与其否定互斥，默认 debug 和默认 release 各启用 8 个集成测试；另有 1 个 compile_fail doctest，需单独运行 docs 测试。源码函数数量不代表执行结果，也不能把两种构建的互斥函数同时算入单次集成运行。默认 overflow-checks 与 debug_assertions 的通常配对是这两项测试的前提；自定义相反组合会使断言失配。

| 原测试函数 | 真实覆盖 |
|---|---|
| bits_and_integer_conversions_preserve_the_declared_representation | bits 极值往返，整数移位窄化、u32/u16、ZERO/ONE/PI |
| checked_ratios_reject_errors_and_truncate_toward_zero | ±1/3、分母零、范围错误、MIN/MAX 可表示边界、from_ratio panic |
| negative_floor_truncation_fraction_and_half_rounding_are_distinct | 9 组正负边界的 floor/trunc/round/ceil/fract、符号与 abs |
| floating_inputs_keep_cast_semantics | 半 LSB 截断、NaN、无穷、极值饱和及 f32 精度损失 |
| wide_rescaling_and_narrowing_are_observable | 负 LSB 乘法向下、宽中间值与窄化、除零、整数 MIN/-1、普通赋值算术 |
| integer_comparisons_do_not_wrap_the_integer_operand | 双向极值比较与整数等价/非等价 |
| checked_builds_preserve_integer_overflow_failures | 仅默认 debug：Add/Sub/Neg/abs/整数乘法/round/ceil/trunc 的溢出 panic |
| unchecked_builds_preserve_integer_wrap_results | 仅默认 release：同组典型 wrap 结果 |
| fixed_coordinates_use_existing_half_open_hit_geometry | x 半开边界、负边界和 MAX/MIN 的精确 f64 桥接 |

这些是有意义的可观察行为用例，未作穷举或声称完整覆盖。原稿尚未断言 Debug 的已实现公开输出；新增独立测试核对 ZERO、负 LSB 的前缀/数值字符串，以及 MAX 在 Debug 中呈现 f32 精度损失后的字符串。它使修正后源码为 10 个函数、每个默认 profile 为 9 个集成测试，并保留 doctest 单独计数。

修订 002 仅整理候选 `fixed.rs` 的排版，并为测试文件增加一个无条件 Debug 行为用例；全部原属性和数值表达式保持原样。`revision-002/corrections/rawfiles/` 保存全部四份最终候选；`revision-002/corrections/source-identity.json` 记录每份 before/after raw/LF 身份。增量补丁适用于原候选补丁之后，完整替代补丁适用于原冻结 Apex 基准，两者是不同应用基准的同一结果，不能顺序都应用。

- `revision-002/corrections/format-and-debug-coverage.incremental.patch`：3,335 字节，SHA256 `88a92a883bc8e9e2fcaad1b81590d7fb3e64fea5464c889e56e36d9eb396496b`。
- `revision-002/corrections/format-and-debug-coverage.cumulative.patch`：15,376 字节，SHA256 `0b5b7ef7a7541a678f61466dc816d5b9085fbe72ad371ba5e15086035a524b16`。

两份修正补丁均逐 hunk 精确重建 rawfiles；忽略空白后新旧 fixed.rs 完全一致，包括原 must_use 属性，数值公式未变。终检确认原候选含 manifest 的 36 个文件全字节未变，结果在 `revision-002/correction-verification.json`，实际工具命令结果保存在 `revision-002/verification-command.json`。

候选原 `checks/first-failure` 和 `checks/missing-guessed-path` 的文件由 prepare.py 用字符串重新写出，不能作为本次真实执行日志；本次完整保存它们以便追溯，并独立重算实际数据身份。其它历史 static 命令记录也仅支持其写明的静态范围，不支持 Cargo、Rust 类型检查或测试通过的结论。

本次建议：基础数值语义无已发现的阻断项；若采用格式和 Debug 覆盖补充，使用修订 002 的完整替代补丁进入后续实际验收；不要把它视为已通过 Cargo/Clippy/格式检查或全 MirUI 完成。必要执行仍为 fixed_point 的默认 debug 与默认 release 测试、compile_fail doctest、apex-core 回归、fmt 和 Clippy。当前 `rust_tests=not_run`、`feature_coverage=not_verified`、`performance_acceptance=null`。
