# Apex 验收与性能测试复用手册（VERIFICATION_PLAYBOOK）

> 更新日期：2026-12-20 · 适用版本：Apex 工作区（`rust-toolchain.toml` 固定 1.96.1）
>
> 目的：把「格式检查 → 静态检查 → 全量测试 → 覆盖率清单门禁 → Release 构建 → 性能基准 →
> 跨平台（Windows 本机 / Linux 虚拟机）验证 → 产物清理」固化为一组**可直接复制运行**的脚本，
> 避免每次重复编写与重复消耗上下文。所有脚本只依赖系统自带工具（Git Bash、PowerShell、
> Python 3 + `paramiko`），不向仓库写入任何临时脚本文件。

---

## 0. 原则

1. **产物不落库**：测试期间的所有日志、逐帧 CSV、临时脚本、源码压缩包统一放在 `.audit_tmp/`（已被
   `.gitignore` 忽略，如未忽略则手动删除），验收结束后整目录删除。
2. **二进制不残留**：`target/` 是纯构建缓存，验收结束可整体删除；发布体积类指标需在删除前测量。
3. **覆盖率三清单是交付物**：`components.toml` / `features.toml` / `behaviors.toml` 由
   `apex component-manifest|feature-manifest|behavior-manifest` 生成，体积只有十余 KB，
   验收结束后移动到仓库根目录保留（与 `docs/guides/COMPONENT_MATRIX.md` 的引用路径一致），
   不要随 `.audit_tmp/` 一起删除。
4. **Linux 虚拟机同样清理**：远端源码目录、源码包、Cargo registry 缓存、apt 下载缓存都要在测试
   结束后删除（见 §5）。

## 1. 环境矩阵

| 环境 | 地址 / 工具链 | 说明 |
|---|---|---|
| Windows 本机 | Git Bash + Rust 1.96.1（`rust-toolchain.toml` 自动选择） | 主验收环境；软件后端 `--software` 默认开启 |
| Linux 虚拟机 | `root@192.168.37.131`（Ubuntu 26.04，2 vCPU / 3.3 GiB） | 工具链预装在 `/root/software/rust`（rustc 1.100.1），需临时移除 `rust-toolchain.toml` |

虚拟机系统依赖（只需装一次，测试后 `apt-get clean`）：

```bash
apt-get update && apt-get install -y \
  build-essential pkg-config \
  libxkbcommon-dev libxkbcommon-x11-dev libx11-dev libxcb1-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxcb-render0-dev libxcb-xkb-dev \
  libwayland-dev libxrandr-dev libxi-dev libxcursor-dev \
  libgl1-mesa-dev libegl1-mesa-dev libfontconfig1-dev xvfb
```

## 2. Windows 本机一键验收脚本（Git Bash）

保存为任意临时位置（例如 `.audit_tmp/verify-windows.sh`），在仓库根目录执行 `bash .audit_tmp/verify-windows.sh`。

```bash
#!/usr/bin/env bash
# Apex Windows 本机验收：fmt → clippy → 全量测试 → Release 构建 → 基准 → CLI 冒烟
set -u
cd "$(dirname "$0")/.." || exit 1
mkdir -p .audit_tmp
fail=0

echo "[1/7] cargo fmt --check"
cargo fmt --all -- --check > .audit_tmp/fmt.log 2>&1 || { echo "  FAIL fmt"; fail=1; }

echo "[2/7] cargo clippy (workspace, all targets, all features)"
cargo clippy --workspace --all-targets --all-features -- -D warnings \
  > .audit_tmp/clippy.log 2>&1 || { echo "  FAIL clippy"; fail=1; }

echo "[3/7] cargo test (workspace, all targets, all features)"
cargo test --workspace --all-targets --all-features --no-fail-fast \
  > .audit_tmp/test.log 2>&1 || { echo "  FAIL test"; fail=1; }
grep -c "test result: ok" .audit_tmp/test.log | xargs echo "  test binaries ok:"
grep -n "FAILED\\|panicked" .audit_tmp/test.log | head

echo "[4/7] Release 构建"
cargo build --release -p apex-workbench -p apex-ui > .audit_tmp/build.log 2>&1 || { echo "  FAIL build"; fail=1; }
cargo build --release -p apex-ui --example hello > .audit_tmp/hello_build.log 2>&1 || { echo "  FAIL hello"; fail=1; }

echo "[5/7] 覆盖率三清单门禁（清单文件位于仓库根目录）"
for k in component feature behavior; do
  ./target/release/apex.exe "${k}-check" --manifest "${k}s.toml" --min 1.0 || fail=1
done

echo "[6/7] 性能基准（各 60 秒，软件后端）"
# 逐帧 CSV 用于离线分析（可选，设置环境变量后导出）
APEX_BENCHMARK_FRAMES_CSV=.audit_tmp/table.csv \
  ./target/release/apex-workbench.exe --benchmark-table --software > .audit_tmp/table.log 2>&1
./target/release/apex-workbench.exe --benchmark --software > .audit_tmp/stress.log 2>&1
grep -o "scenario=.*passed=[a-z]*" .audit_tmp/table.log  | head -1
grep -o "scenario=.*passed=[a-z]*" .audit_tmp/stress.log | head -1
grep -q "passed=true" .audit_tmp/table.log  || { echo "  Table benchmark FAILED"; fail=1; }
grep -q "passed=true" .audit_tmp/stress.log || { echo "  Stress benchmark FAILED"; fail=1; }

echo "[7/7] CLI / 无头冒烟"
./target/release/apex.exe bench --stress 256 --json \
  --hello-bin target/release/examples/hello.exe > .audit_tmp/bench.json 2>&1 || fail=1
./target/release/examples/hello.exe --software --idle-check > .audit_tmp/idle.log 2>&1 || fail=1
./target/release/apex-workbench.exe --headless > .audit_tmp/headless.log 2>&1 || fail=1

echo "==== 结果 ===="
[ $fail -eq 0 ] && echo "ALL PASS" || echo "HAS FAILURES (fail=$fail)"
exit $fail
```

### 2.1 基准判定口径（`src/app.rs` `DesktopBenchmark::budget_met`）

| 指标 | 阈值 | 说明 |
|---|---|---|
| `fps` | ≥ `0.9 × rate`（`≥100 Hz` 时 ≥ `0.99 × rate`） | 60s 实测帧率 |
| `frame_cadence.p95` | ≤ `1000 / rate` ms | 帧间隔 p95 |
| `max_consecutive_late_intervals` | < 2 | 连续迟到帧上限 |
| `sync.p95` | < 1.5 ms | 同步阶段（build + reconcile + layout + paint）p95 |
| `render.mean` | < 3.0 ms | 渲染均值 |
| `render.p95` | < 4.0 ms | 渲染 p95 |
| `render_under_4ms` | ≥ 95% | 4 ms 以内帧占比 |
| `gpu_frames` | Software 后端必须为 0 | 防止误走 GPU 路径 |
| `scrolled_frames` | Table 场景 ≥ 95% 帧发生滚动 | 防止空转刷帧 |

场景：`--benchmark` = Stress（默认 120 Hz 动画压力）；`--benchmark-table` = Table（60 Hz 虚拟表格滚动）。

## 3. 覆盖率三清单门禁

```bash
# 重新生成（仅在清单需要更新时）
./target/release/apex.exe component-manifest --out components.toml
./target/release/apex.exe feature-manifest   --out features.toml
./target/release/apex.exe behavior-manifest  --out behaviors.toml
# 门禁校验（100% 才通过）
./target/release/apex.exe component-check --manifest components.toml --min 1.0
./target/release/apex.exe feature-check   --manifest features.toml   --min 1.0
./target/release/apex.exe behavior-check  --manifest behaviors.toml  --min 1.0
```

对应的 Rust 行为契约测试为 `tests/manifest_closure.rs`（随全量测试一起执行）。

## 4. Linux 虚拟机远程验证（paramiko）

虚拟机 2 vCPU 软件光栅下用于验证**可移植性**（编译、测试、无头运行），不作为帧率达标依据。

### 4.1 上传源码包（本地 Git Bash）

```bash
# 排除构建产物与临时目录，只打包源码
tar --exclude=./target --exclude=./.git --exclude=./.audit_tmp --exclude=./.workbuddy-ai \
    -czf .audit_tmp/apex-src.tar.gz .
```

`.audit_tmp/upload.py`：

```python
import os, time, paramiko

HOST, USER, PASS = "192.168.37.131", "root", "1234"
LOCAL = os.path.join(os.path.dirname(__file__), "apex-src.tar.gz")

def main():
    t0 = time.time()
    c = paramiko.SSHClient()
    c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    c.connect(HOST, username=USER, password=PASS, timeout=15)
    sftp = c.open_sftp()
    sftp.put(LOCAL, "/root/apex-src.tar.gz")
    sftp.close()
    print("uploaded %.2f MB in %.1fs" % (os.path.getsize(LOCAL) / 1e6, time.time() - t0))
    _, out, err = c.exec_command(
        "rm -rf /root/apex && mkdir -p /root/apex && "
        "tar -xzf /root/apex-src.tar.gz -C /root/apex && ls /root/apex | head"
    )
    print(out.read().decode("utf-8", "replace"))
    print(err.read().decode("utf-8", "replace"))
    c.close()

if __name__ == "__main__":
    main()
```

### 4.2 远端命令执行器 `.audit_tmp/vm.py`

```python
import os, sys, paramiko

def run(cmd, timeout=120):
    c = paramiko.SSHClient()
    c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    c.connect("192.168.37.131", username="root", password="1234", timeout=15)
    _, stdout, stderr = c.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace")
    err = stderr.read().decode("utf-8", "replace")
    code = stdout.channel.recv_exit_status()
    c.close()
    return code, out, err

if __name__ == "__main__":
    cmd = " ".join(sys.argv[1:]) if len(sys.argv) > 1 else "uname -a"
    code, out, err = run(cmd, timeout=int(os.environ.get("VM_TIMEOUT", "120")))
    print("exit", code)
    print(out[-8000:])
    if err.strip():
        print("STDERR:", err[-3000:])
```

调用示例（Git Bash 中整条命令用单引号包裹，避免 `$VAR` 被本地 shell 展开）：

```bash
VM_TIMEOUT=300 python .audit_tmp/vm.py 'source /root/apex_env.sh 2>/dev/null; uname -a'
```

### 4.3 远端验证步骤

```bash
# 环境变量（写入 /root/apex_env.sh 方便复用）
cat > /root/apex_env.sh <<'EOF'
export RUSTUP_HOME=/root/software/rust
export CARGO_HOME=/root/software/rust/.cargo
export PATH=/root/software/rust/.cargo/bin:$PATH
EOF

# 1) 工具链与版本（VM 上 rustc 1.100.1，需临时移除固定版本的 rust-toolchain.toml）
source /root/apex_env.sh && cd /root/apex && rm -f rust-toolchain.toml && rustc -V

# 2) 关键测试子集（与平台无关的文本 / 虚拟列表 / 布局 / 表格 / 性能缓存）
cargo test --release -p apex-ui --lib text
cargo test --release -p apex-ui --test components_virtual_list \
  --test layout_relayout_and_converge --test runtime_virtual_table \
  --test text_v5_measure_cache_and_segmented --test components_v5_perf_and_token_lint

# 3) Release 构建（保持仓库官方 profile：opt-level="z" + fat LTO + strip）
cargo build --release -p apex-workbench

# 4) 无头冒烟
./target/release/apex-workbench --headless

# 5) Xvfb 下跑 60s Table 基准（仅作记录；2 vCPU 软件光栅预期不达标）
xvfb-run -a ./target/release/apex-workbench --benchmark-table --software
```

### 4.4 虚拟机清理（必须执行）

```bash
rm -rf /root/apex /root/apex-src.tar.gz /root/apex_env.sh \
       /root/prof.log /root/vm.csv /root/vm.stages.csv /root/vm_test.log /root/vm_bench.log /tmp/build.log
rm -rf /root/software/rust/.cargo/registry /root/software/rust/.cargo/git
apt-get clean && rm -f /var/cache/apt/archives/*.deb
df -h / | tail -1
```

## 5. 逐帧 CSV 离线分析脚本

基准运行时设置 `APEX_BENCHMARK_FRAMES_CSV=<path>` 会导出逐帧 CSV（主文件列：
`sequence,window_sequence,elapsed_ns,interval_ns,render_ns,prepare_ns,present_ns,sync_ns`；
同名 `.stages.csv` 记录 `paint_list_ns/damage_ns/raster_ns` 等原生阶段）。

```python
#!/usr/bin/env python3
"""统计逐帧 CSV 的 sync 阶段分位数并定位最慢帧。用法: python analyze_frames.py table.csv"""
import statistics, sys

path = sys.argv[1] if len(sys.argv) > 1 else ".audit_tmp/table.csv"
rows = []
with open(path, encoding="utf-8") as handle:
    for line in handle:
        if line.startswith("#") or line.startswith("sequence"):
            continue
        parts = line.strip().split(",")
        if len(parts) < 8:
            continue
        rows.append([int(v) for v in parts[:8]])

sync = [r[7] / 1e6 for r in rows]          # sync_ns → ms
ordered = sorted(sync)
n = len(ordered)
for p in (50, 75, 90, 95, 97, 99, 100):
    print(f"p{p:<3} {ordered[min(n - 1, int(n * p / 100))]:.3f} ms")
print(f"mean {statistics.mean(sync):.3f} ms  frames={n}")
slowest = sorted(range(n), key=lambda i: -sync[i])[:20]
print("slow frames (index, ms):", [(i, round(sync[i], 2)) for i in sorted(slowest)])
```

### 5.1 60 分钟长稳（内存）采样脚本

```python
#!/usr/bin/env python3
"""启动 hello --software --soak-seconds=N，按 15s 采样工作集内存。
用法: python soak.py target/release/examples/hello.exe 3600 .audit_tmp/soak.log .audit_tmp/soak_mem.csv
判定：稳态 60s 后增长与峰值相对基线 ≤ 5%。
"""
import csv, ctypes, ctypes.wintypes as wt, os, subprocess, sys, time

class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
    _fields_ = [
        ("cb", wt.DWORD), ("PageFaultCount", wt.DWORD),
        ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
        ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
        ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
        ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t),
    ]

kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)
kernel32.OpenProcess.restype = wt.HANDLE
kernel32.OpenProcess.argtypes = [wt.DWORD, wt.BOOL, wt.DWORD]
psapi.GetProcessMemoryInfo.argtypes = [wt.HANDLE, ctypes.POINTER(PROCESS_MEMORY_COUNTERS), wt.DWORD]

def working_set(pid):
    handle = kernel32.OpenProcess(0x0410, False, pid)
    if not handle:
        return None
    try:
        counters = PROCESS_MEMORY_COUNTERS()
        counters.cb = ctypes.sizeof(counters)
        if not psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb):
            return None
        return int(counters.WorkingSetSize)
    finally:
        kernel32.CloseHandle(handle)

exe = os.path.abspath(sys.argv[1])
seconds = int(sys.argv[2]) if len(sys.argv) > 2 else 3600
log = os.path.abspath(sys.argv[3]) if len(sys.argv) > 3 else ".audit_tmp/soak.log"
csv_path = os.path.abspath(sys.argv[4]) if len(sys.argv) > 4 else ".audit_tmp/soak_mem.csv"

with open(log, "wb") as handle, open(csv_path, "w", newline="") as table:
    proc = subprocess.Popen([exe, "--software", f"--soak-seconds={seconds}"],
                            stdout=handle, stderr=subprocess.STDOUT)
    writer = csv.writer(table)
    writer.writerow(["elapsed_s", "working_set_bytes"])
    start = time.time()
    samples = []
    time.sleep(2.0)
    while proc.poll() is None:
        elapsed = time.time() - start
        ws = working_set(proc.pid)
        if ws is not None:
            samples.append((elapsed, ws))
            writer.writerow([f"{elapsed:.1f}", ws])
            table.flush()
        if elapsed > seconds + 120:
            proc.kill()
            break
        time.sleep(15)
    code = proc.wait()
    print(f"exit={code} samples={len(samples)} elapsed={time.time()-start:.1f}s")
    if samples:
        base = next((ws for t, ws in samples if t >= 5.0), samples[0][1])
        steady = next((ws for t, ws in samples if t >= 60.0), base)
        last = samples[-1][1]
        peak = max(ws for _, ws in samples)
        print(f"baseline={base/1048576:.2f}MiB steady60={steady/1048576:.2f}MiB "
              f"last={last/1048576:.2f}MiB peak={peak/1048576:.2f}MiB "
              f"growth5s={(last-base)/base*100:.3f}% growth60s={(last-steady)/steady*100:.3f}%")
```

## 6. 清理脚本

```bash
# Windows 本机（Git Bash，仓库根目录）
rm -rf .audit_tmp          # 诊断日志 / CSV / 临时脚本 / 源码包（文件数少，直接删）
cargo clean                # 清空 target/ 全部构建产物（推荐：一次回收全部缓存与增量目录）
git status --short         # 确认无遗留临时文件
```

```bash
# Linux 虚拟机：见 §4.4
```

> 注意：`.workbuddy-ai/` 是会话元数据目录，**不要删除**。

## 7. 最终实测结果（2026-12-20）

### 7.1 正确性、门禁与冒烟（Windows 本机）

| 项目 | 结果 |
|---|---|
| `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets --all-features -- -D warnings` | 通过（0 警告） |
| 全量 `cargo test --workspace --all-targets --all-features --no-fail-fast` | **395 个测试目标、1689 项测试全部通过**（`passed=1689 failed=0`，`EXIT=0`） |
| 三清单 100% 门禁 | component 74/74（+4 NA）、feature 30/30（+1 NA）、behavior 16/16 |
| Release 产物 | `apex-workbench.exe` 7,816,704 B；`apex.exe` 7,339,008 B；`examples/hello.exe` 841,216 B（`opt-level="z"` + fat LTO + strip） |
| `hello --software --idle-check` | `frames=1 gpu_submissions=0 idle_check=true`（软件后端零 GPU 提交） |
| `apex-workbench --headless` | 14 帧，avg 0.950 ms，p95 2.122 ms（预算 8.333 ms） |
| `apex bench --stress 256 --json --hello-bin target/release/examples/hello.exe` | `passed=true`；idle 0；static p50 0.128 / p99 0.182 ms；list_100k_scroll 0.147 ms；scene_batches 2；shaping 0.9339；glyph 0.9904；hello 0.8022 MB |
| 60 分钟长稳 soak（`hello --soak-seconds=3600`，15 s 采样） | `exit=0`，236 样本 / 3608 s；基线 18.96 MiB、60 s 稳态 19.00 MiB、峰值 19.67 MiB；峰值相对基线 +3.74%、60 s 稳态增长 +0.2%（≤5% 达标） |

> 全量测试备注：`cli_cli_pipeline` 内含真实无头计时预算断言（p99 ≤ 4 ms、list_100k ≤ 1 ms）。在宿主 CPU 被限频至 2.1 GHz 且负载 77% 时曾偶发失败一次，随后单独重跑与整轮重跑均通过；属于时序型断言的宿主负载抖动，非功能回归。

### 7.2 性能基准（Windows 本机，x86_64，软件后端，Release 构建）

| 场景 | 次数 | `passed` | `sync_p95` | `render_avg` | `render_p95` | `under 4ms` | `fps` | `cadence_p95` | `max_late` |
|---|---|---|---|---|---|---|---|---|---|
| Table 60s（60 Hz 虚拟表滚动，3612/3612 滚动帧） | 5（低负载时段） | 5/5 ✅ | 1.037–1.426 ms | 2.26–2.46 ms | 3.07–3.51 ms | 98.3–99.5% | 60.19 | 16.617 ms | 0 |
| Table 60s（同一二进制，宿主 CPU 锁 2.1 GHz、负载 64–77% 时段） | 3 | 1/3 ⚠️ | 1.182 / 1.319 / 1.395 ms | 2.75–2.90 ms | 3.968 / 4.106 / 4.128 ms | 95.35 / 93.88 / 93.52% | 60.19 | 16.617 ms | 0 |
| Stress 60s（120 Hz 动画压力，本轮复测） | 1 | 1/1 ✅ | 0.861 ms | 2.104 ms | 3.334 ms | 97.65% | 120.73 | 8.283 ms | 1 |

结论：Stress 场景稳定达标；Table 场景在宿主 CPU 未被限频时 5/5 达标，当前宿主机 `CurrentClockSpeed=MaxClockSpeed=2100 MHz`（电源/散热降频）且后台有 IDE 与虚拟机占用时处于 4 ms 阈值边缘（`prepare_p95` 3.26–3.41 ms 占 `render_p95` 的 80%，Table 每帧整帧重绘，瓶颈为 1620×1110 整帧软件光栅）。

本轮性能相关改动（叠加在上一轮快速哈希 / 缓冲复用之上）：

- **局部几何刷新**（`layout/tree.rs`、`components/paint.rs`、`components/tree.rs`）：`LayoutTree` 新增 `subtree_sizes`、`epoch`、`incremental_boundaries`，容器失效在边界内只重算边界子树（`compute_incremental`，失败回退全量）；`Ui` 新增 `geometry_roots` / `incremental_boundaries` / `layout_full_this_frame`，`sync_at` 仅对受影响根做 `refresh_partial_geometry`（祖先已覆盖则跳过，隐藏与投影由 `ancestor_state` 沿父链累积）。
- **`rect_and_content_within` 修复**（`layout/tree.rs`）：一次查询同时返回边框盒与可选内容盒，修复内容盒宽/高为 0（无系统字体时文本宽度 0）时连带丢失边框盒导致控件矩形整体缺失的回归；同时去掉两处重复查找。
- **伤害追踪**（`scene/damage.rs`）：单矩形覆盖快速路径；超过 3 矩形预算时合并为包围矩形而非整帧重绘。
- **软件光栅**（`apex-render/software/raster.rs`、`framebuffer.rs`）：`QuadPaint` 行采样 + 逐像素线性渐变、透明普通混合跳过、`fast_round` 行内批量填充 + 解析 AA 边缘、`first_opaque` 跳过清屏、区域并行 workers 恢复为 `area ≥ 512 KB` 时启用全部线程。
- **字形布局缓存**（`text/atlas.rs`、`text/shape.rs`）：`ShapedText.cache_id` + `Atlas.layouts` LRU（511 项）+ 单遍 `GlyphLayout::draw`。
- **主题缓存**（`components/tree.rs`）：`Mounted.resolved_theme`，`theme_for` 直接读取，`invalidate_theme` 向下传播。
- **清理**：移除全部临时 `prof` 探针与诊断输出（`lib.rs` 的 `prof` 模块、`paint.rs`/`presenter.rs`/`layout/tree.rs`/`virtual_list.rs` 的探针），`print_stderr`/`print_stdout` 在 clippy deny 下保持零输出。

### 7.3 Linux 虚拟机（Ubuntu 26.04，2 vCPU / 3.3 GiB，rustc 1.100.1，软件后端）

| 项目 | 结果 |
|---|---|
| 测试子集（lib `text` 35 项 + `components_virtual_list` 2 / `layout_relayout_and_converge` 5 / `runtime_virtual_table` 2 / `text_v5_measure_cache_and_segmented` 4 / `components_v5_perf_and_token_lint` 2） | **50 项全部通过**（6 个测试目标） |
| `cargo build --release -p apex-workbench`（官方 fat LTO 配置） | 成功（依赖首次编译 4m38s，工作区 1m34s），产物 11,526,544 B |
| `apex-workbench --headless` | 成功（14 帧，avg 1.108 ms，p95 3.240 ms，预算 8.333 ms） |
| `xvfb-run -a apex-workbench --benchmark-table --software`（1080×740 @ scale 1.0） | 可运行；**未达标**：`passed=false`，`sync_p95 2.334 ms`（>1.5）、`render_p95 4.586 ms`（>4.0）、`render_under_4ms 92.14%`（<95%）、`prepare_p95 4.169 ms`、`layout_p95 1.230 ms`、`paint_p95 0.894 ms`、`max_late 1`；达标项：`fps 60.19`、`cadence_p95 16.617 ms`、`scrolled_frames 3612/3612`、`gpu_frames 0` |

虚拟机验证后已清理：`/root/apex`、`/root/apex-src.tar.gz`、`/root/apex_env.sh`、全部测试/基准日志、`~/.cargo/registry`、`apt` 缓存（根分区由 15G 降至 13G）。

### 7.4 仍如实标注的未达标 / 未覆盖项

- 端到端冷启动 ≤ 95 ms：当前 125–212 ms（耗时集中在 Win32 `CreateWindowExW` + DWM 首次映射，框架自身首帧 2–11 ms）。
- Windows 本机 Table 60s：低负载时 5/5 达标（`render_p95` 3.07–3.51 ms）；宿主 CPU 被限频到 2.1 GHz 时处于阈值边缘（本轮 3 次中 1 次通过，`render_p95` 3.97–4.13 ms、`under 4ms` 93.5–95.3%），瓶颈为整帧软件光栅 `prepare_p95` 3.26–3.41 ms。
- Linux 虚拟机 2 vCPU 软件光栅下 Table 60s 未达标（见 §7.3，无 GPU 硬件受限），仅用于验证可移植性与编译/测试/无头运行。
- 180 Hz 物理显示与输入到像素 p95：本机无 180 Hz 物理屏，未采集。
- 真机无障碍走查（读屏）未做人工验证，仅自动化 a11y 树断言覆盖。

## 8. crates.io 发布元数据与 rustdoc 验收

### 8.1 目录与包名映射

crates.io 上 `apex` 与 `apex-macros` 已被占用，因此发布名统一采用 `apex-ui*`。本轮目录重构后，全部框架源码合并到根包 `src/`，`crates/` 目录已删除；库目标名与依赖键保持旧名，源码 `use apex::…` 不需要改动：

| 目录 | 发布名 | 库目标名 / 依赖键 | 说明 |
|---|---|---|---|
| 根目录 `src/` | `apex-ui` | `apex` | 框架本体，含基础/渲染/桌面/图标/通知模块 |
| `macros/` | `apex-ui-macros` | `apex_macros` / `apex-macros` | proc-macro 必须独立成 crate |
| `testing/` | `apex-ui-test` | `apex_test` / `apex-test` | `publish = false`，避免发布依赖环 |
| `examples/workbench/` | `apex-workbench` | 原名不变 | `publish = false`，原根 `src/` 工作台 |
| `apps/*` | `apex-app-*` | 原名不变 | `publish = false`，三个独立示例应用 |

`macros/src/component.rs::ui_crate` 已增加 `apex-ui` 与 `apex_ui → apex` 的解析分支，过程宏在包改名后仍能定位 UI crate。合并后的旧路径通过 `pub extern crate self as apex_base / apex_render / apex_desktop / apex_icons / apex_notify` 兼容：内部源码继续写 `apex_base::…`，集成测试用 `extern crate apex as apex_base;` 等别名接入，外部用户可用 `apex::apex_base::…`。

平台 feature 由根包统一提供：`windows` / `macos` / `linux` 与既有 `logging` 等特性一样，可通过 `apex = { workspace = true, features = ["logging"] }` 继承配置。CI 工作流中旧的 `-p apex-ui-desktop` / `-p apex-ui-render` 已合并为 `-p apex-ui --all-features` / `-p apex-ui --features gpu`。

发布排除规则由 `[workspace.package].exclude` 统一继承，与 `.gitignore` 对齐：`.github/`、`.idea/`、`.vscode/`、`.ccgui/`、`.workbuddy-ai/`、`.audit_tmp/`、`logs/`、`*.log`、`build/`、`target/`、`docs/` 均不会进入 `.crate` 包。`.github/workflows/publish.yml` 在推送 `v*` 标签时校验 `Cargo.toml` 版本与标签一致、校验清单与排除规则，然后按依赖顺序 `cargo publish`；手动触发可勾选 `dry_run` 仅做打包验证。需要在仓库 Secrets 配置 `CARGO_REGISTRY_TOKEN`。

### 8.2 元数据字段与命令

`[workspace.package]` 统一提供 `edition = "2024"`、`version = "0.1.0"`、`rust-version = "1.96"`、`license = "Apache-2.0"`、`repository`/`homepage`（`https://github.com/nianliu-wjj/apex`）、`readme = "README.md"`、`keywords`、`categories`、`publish = true`；每个包单独覆盖 `description`、`documentation`（`https://docs.rs/<发布名>`）与更精确的分类。工作区依赖 `apex = { package = "apex-ui", path = ".", version = "0.1.0" }` 满足 crates.io 对路径依赖必须带版本的要求。

```bash
# 元数据完整性（当前仅两个可发布包）
for p in apex-ui-macros apex-ui; do
  cargo package --list --allow-dirty -p "$p" | head -3
done

# 按依赖顺序发布（0.1.0 已发布；本次重构暂不重新发布）
cargo publish -p apex-ui-macros
cargo publish -p apex-ui
```

### 8.3 rustdoc 验收

公共 API 已由 `missing_docs = "deny"` 强制有文档；本轮补齐 6 个示例/测试模块入口的 `//!` 文档，并把 26 处紧邻条目的普通注释转换为 `///`。验证命令：

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
cargo test --workspace --doc --all-features
```
