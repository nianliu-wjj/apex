# MirUI Q24.8 最小提案：未实施、未运行 Rust 测试

固定 `W-Mai/mirui v0.61.1`，截至用户指定的 2026-12-11；commit `7fcb3b33cc083fdd9635b9a300d72854d3b7b624`，root tree `d835b67b9e7f4c04e57d9d65f86e259bdf55f252`。完整来源通过 `rg --files target/reference` 发现为 `../mirui-inventory-proposed/acquisition/archive/repository-source`。本目录仅保存提案与静态核验，不修改生产、正式 evidence 或 Git。

`apex-fixed-point.patch` 只改四个路径：新增 `apex_core::Fixed` 的 Q24.8 基础数值 API、从 crate 根导出、为既有 `Point` 加 `from_fixed` 精确桥接、增加边界测试。`Point` 保持既有 f64 坐标，桥接的每个 Q24.8 位值都能精确表示；命中测试复用既有 Rect 的半开边界。整个布局和绘制链仍未改为定点，不能据此声明 MirUI 的 UI、布局、渲染、输入或全部 fixed-point 功能完成。

公开可观察性由原源码确认：`src/types/mod.rs:2,13` 导出 fixed 模块和 Fixed/Fixed64；`src/lib.rs:110,367` 导出 types 并把 Fixed 放入 prelude；`src/types/mod.rs:23` 的 Point 坐标实际使用 Fixed。Apex 当前 `geometry.rs` 的 Point 使用 f64，Rect 使用 f32；全 crates 搜索 `Fixed64|Q24.8|Q48.16|checked_ratio|fixed.point` 没有现成通用数值实现。提案复用 Point 和 Rect 的现有能力，不新增占位字段。

已读 `evidence/parity/mirui/README.md`、manifest、frozen target 和 `semantic-review.json`。`docs/ui-docs/README.md`、REA-ATLAS 索引和 projects-all 的 29 篇目录没有 MirUI；该目录先后用普通 rg、`--no-ignore`、`-uuu -a` 搜索 MirUI/Q24/fixed-point 均无命中，因此本地旧 REA 文档不能充当 MirUI 契约。首个空匹配 exit 1 与之后一次缺失猜测路径 stderr 保存在 checks；缺失路径不作为证据。

## 原源码契约和提案边界

| 源码入口 | 实际契约 | 本提案 |
|---|---|---|
| fixed.rs:47,52,57 | from_bits/to_bits 原位往返；from_int 左移8保留低32位，超范围不会因移位而 panic | 含基础 API 与极值测试 |
| fixed.rs:65,85 | checked_ratio 用 i64 缩放后除法截向零；分母0或结果越界返回 None；from_ratio 两类错误都 assert | 含 ±1/3、最小最大可表示位值和错误测试 |
| fixed.rs:96,118,129,136,142,172 | to_int/floor 向下；trunc_to_int 截向零（MIN 的中间取负在 checked build panic）；round 半值向正无穷；ceil；fract 是非负 floor 残差 | 含负半值、负1LSB、MIN 和 MAX 测试 |
| fixed.rs:147,153 | f32×256 后 Rust 整数 cast：截向零、越界饱和、NaN→0；to_f32 大值丢精度 | 含转换测试；Point 桥接自行用 f64 精确转换 |
| fixed.rs:375–474 | Add/Sub/Neg/Abs/整数乘法按 Rust 溢出检查；Fixed×Fixed 用完整 i64 乘积再右移（负数向下），窄化 wrap；Fixed÷Fixed 用 i64 左移和截向零除法再窄化 wrap；除零总 panic，整数 MIN/-1 总 panic | 含普通算术、赋值和两种构建的溢出测试；尚未运行 |
| fixed.rs:510–536 | 与 i32 比较在 i64 中缩放整数，避免极值整数缩放 wrap | 含双向比较测试 |
| fixed.rs:178–365,916 | map_range/map01、sqrt/rsqrt、三角函数/atan2、golden ratio；Display 无 precision 时两位截断，有 precision 时 decimal 半偶舍入并处理宽度/填充 | 全部待实现与验收；Debug 已包含 |
| fixed.rs:568–844 | Fixed64 是公开 Q48.16；from_fixed 左移8；to_fixed 先算术右移8再饱和；普通 Mul 用 i64 产品、普通 Div 用 i64 左移；wide 版本用 i128，窄化保留低64位 | 全部待实现与验收，不能统一改为饱和或仅 wide 算法 |
| fixed.rs 的 native 注解；mirui-macros/src/native_attr.rs:1741–1764,2260 | 原 impl 被宏保留；另生成 thunk 在调用前检查并返回指定 NativeTrap。与普通 Rust 的 panic/wrap 是两个可达执行契约 | MRVM/native 绑定及 trap 契约仍待实现；本提案不冒充包含 |
| Cargo.toml:68,166；src/types/fixed.rs | persistence 可选依赖 serde；Fixed/Fixed64 本身无 Serialize/Deserialize derive 或全源码手写 trait impl | 不添加虚构 serde 契约或新依赖 |
| extensions/live/src/wire/types.rs:393；codec.rs:85,167；device/mod.rs:1472–1494 | live 实际使用 FixedBits(i32)；tag3 后 little-endian i32，并通过 to_bits/from_bits 交换 | 协议与device/host行为待实现；from_bits/to_bits 不等于协议验收 |

所有共享通用数值、ECS、MRVM、live 功能仍在任务范围。只排除专属裸机 MCU、NuttX、ESP32、MIRX 格式功能，本提案没有新增排除项。

## 静态结果和后续必要执行

`prepare.py` 首次运行逐一核对完整 3323 blob、39,675,511 原始字节的 SHA256、Git blob SHA1 和长度，与正式源 manifest 一致；全部 raw/LF 身份在 `full-upstream-source-identity.json`。选定原源码原字节在 `reference/source`；Apex 三个基准文件在 `base-source`，两次初始和末次读取相同，只代表局部 worktree 快照。补丁和每个提案文件的身份在 `source-identity.json`，不声称冻结整个 Apex HEAD 或 worktree。后续 `--refresh-proposal` 只重读选定原源码与基准并生成补丁，复用首次完整 blob 核验。

`verify-static.py` 仅检查补丁按 LF 基准逐 hunk 重建为提案文件、身份、原源码锚点与独立整数预期。它不编译或执行 Rust、MirUI、Cargo、浏览器或原生程序；这些静态检查不是行为验收。静态审读发现并改正了两个尚未运行的测试问题：异类闭包数组显式转换为 fn 指针；现有 Getter 返回 &f64，断言应解引用。

在 root 的当前 Cargo 进程结束并由 root 选择实施本补丁后，必要检查是：

```powershell
cargo test -p apex-core --test fixed_point
cargo test -p apex-core --release --test fixed_point
cargo test -p apex-core --doc
cargo test -p apex-core
cargo fmt --check
cargo clippy -p apex-core --all-targets -- -D warnings
```

debug/release 测试按默认 profile 的 overflow-checks 解释，不支持用相反的 RUSTFLAGS 混合其断言。上游与 Apex Rust 测试全部 `not_run`，`feature_coverage=not_verified`，`performance_acceptance=null`；没有全 MirUI 完成率或性能结论。
