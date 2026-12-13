import csv
import pathlib
import statistics

p = pathlib.Path(r"C:\Users\nianliu\AppData\Local\Temp") / "apex-60s-180hz-gpu-novsync.csv"
lines = p.read_text(encoding="utf-8").splitlines()
hi = next(i for i, l in enumerate(lines) if l.startswith("sequence,"))
rows = [r for r in csv.DictReader(lines[hi:]) if r["interval_ns"] and r["render_ns"]]
iv = [int(r["interval_ns"]) / 1e6 for r in rows]
rd = [int(r["render_ns"]) / 1e6 for r in rows]
n = min(len(iv), len(rd))
pairs = [(rd[i], iv[i]) for i in range(1, n)]
xs = [a for a, _ in pairs]
ys = [b for _, b in pairs]
mx, my = statistics.mean(xs), statistics.mean(ys)
num = sum((x - mx) * (y - my) for x, y in pairs)
den = (sum((x - mx) ** 2 for x in xs) * sum((y - my) ** 2 for y in ys)) ** 0.5
print(f"corr(render, interval) = {num / den:.3f}")

slow = [r for r, i in pairs if i >= 6.0]
fast = [r for r, i in pairs if i < 6.0]
print(f"interval>=6ms: {len(slow)}/{len(pairs)}")
print(f"  render p50={statistics.median(slow):.2f} p95={sorted(slow)[int(len(slow) * 0.95)]:.2f}")
print(f"interval< 6ms: {len(fast)}/{len(pairs)}")
print(f"  render p50={statistics.median(fast):.2f} p95={sorted(fast)[int(len(fast) * 0.95)]:.2f}")
