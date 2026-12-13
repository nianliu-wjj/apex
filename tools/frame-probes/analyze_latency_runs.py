import csv
import pathlib

BUDGET = 1000 / 165


def analyze(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    hi = next(i for i, l in enumerate(lines) if l.startswith("sequence,"))
    rows = [r for r in csv.DictReader(lines[hi:]) if r["interval_ns"]]
    iv = [int(r["interval_ns"]) / 1e6 for r in rows]
    ordered = sorted(iv)

    def pct(q):
        return ordered[min(len(ordered) - 1, int(len(ordered) * q))]

    late = [v > BUDGET for v in iv]
    runs, cur = [], 0
    for flag in late:
        if flag:
            cur += 1
        elif cur:
            runs.append(cur)
            cur = 0
    if cur:
        runs.append(cur)
    return {
        "n": len(iv),
        "p50": pct(0.5),
        "p95": pct(0.95),
        "p99": pct(0.99),
        "late": sum(late),
        "late_pct": 100 * sum(late) / len(iv),
        "max_run": max(runs) if runs else 0,
        "runs": len(runs),
        "mean_run": (sum(runs) / len(runs)) if runs else 0.0,
    }


for n in (1, 2, 3):
    path = pathlib.Path(r"C:\Users\nianliu\AppData\Local\Temp") / f"apex-lat{n}.csv"
    r = analyze(path)
    print(
        f"latency={n}: n={r['n']} p50={r['p50']:.3f} p95={r['p95']:.3f} p99={r['p99']:.3f} "
        f"late={r['late']} ({r['late_pct']:.1f}%) runs={r['runs']} "
        f"max_run={r['max_run']} mean_run={r['mean_run']:.2f}"
    )
