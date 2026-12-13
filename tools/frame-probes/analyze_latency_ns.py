import csv
import pathlib

# Apex 的 FramePacer 用 `1_000_000_000 / hz` 纳秒整数间隔；判定必须用同一单位，
# 否则 6.060606...ms 的理论周期会被浮点预算 6.061ms 误判为超标。
INTERVAL_NS = 1_000_000_000 // 165


def analyze(path, label):
    lines = path.read_text(encoding="utf-8").splitlines()
    hi = next(i for i, l in enumerate(lines) if l.startswith("sequence,"))
    rows = [r for r in csv.DictReader(lines[hi:]) if r["interval_ns"]]
    ns = [int(r["interval_ns"]) for r in rows]
    ordered = sorted(ns)

    def pct(q):
        return ordered[min(len(ordered) - 1, int(len(ordered) * q))] / 1e6

    late = [v > INTERVAL_NS for v in ns]
    runs, cur = [], 0
    for flag in late:
        if flag:
            cur += 1
        elif cur:
            runs.append(cur)
            cur = 0
    if cur:
        runs.append(cur)
    print(
        f"{label}: n={len(ns)} p50={pct(.5):.3f} p95={pct(.95):.3f} p99={pct(.99):.3f} "
        f"interval_ns={INTERVAL_NS} late={sum(late)} ({100*sum(late)/len(ns):.1f}%) "
        f"consecutive_late_runs={len(runs)} max_run={max(runs) if runs else 0}"
    )


for n in (1, 2, 3):
    analyze(
        pathlib.Path(r"C:\Users\nianliu\AppData\Local\Temp") / f"apex-lat{n}.csv",
        f"latency={n}",
    )
