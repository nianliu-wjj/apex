import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[2]
script = root / "scripts/measure-winc-windows.py"
spec = importlib.util.spec_from_file_location("measure", script)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
original = root / "target/winc-windows/windows-2026-12-11-table-120-strict"
folder = root / "target/winc-windows/windows-2026-12-11-table-120-software-supplement"
folder.mkdir(parents=True, exist_ok=False)
executable = m.RELEASE / "apex-workbench.exe"
digest = hashlib.sha256(executable.read_bytes()).hexdigest()
m.checked(m.api("user32", "SetProcessDpiAwarenessContext", m.w.BOOL, m.w.HANDLE)(m.ct.c_void_p(-4)))
samples, rejected = [], []
for path in sorted(original.glob("software-*.json")):
    row = json.loads(path.read_text(encoding="utf-8"))
    row["sample_file"] = str(path.relative_to(root)).replace("\\", "/")
    (rejected if "rejected" in row else samples).append(row)
assert len(samples) == 2
for attempt in range(1, 6):
    row = m.cadence_sample(folder, "software", attempt, [1620, 1110], 120, True, "Table")
    row["sample_file"] = str((folder / f"software-{attempt}.json").relative_to(root)).replace("\\", "/")
    (rejected if "rejected" in row else samples).append(row)
    if len(samples) == m.N:
        break
m.require(hashlib.sha256(executable.read_bytes()).hexdigest() == digest, "binary changed")
result = {"samples": samples, "rejected": rejected, "complete": len(samples) == m.N,
          "cadence_all_samples_passed": len(samples) == m.N and all(r["cadence_budget_met"] for r in samples),
          "workbench_all_samples_passed": len(samples) == m.N and all(r["workbench_internal_pass"] for r in samples)}
if len(samples) == m.N:
    result.update(m.stats(samples, ("fps", "cadence_p95_ms", "render_p95_ms")))
report = {"target_hz": 120, "vsync": True, "scenario": "Table", "client_px": [1620, 1110],
          "scope": "native present callbacks; not physical scanout or input",
          "binary": {"path": str(executable.relative_to(root)), "bytes": executable.stat().st_size, "sha256": digest,
                     "build_source_head": "79431f1"},
          "environment": m.windows_environment(), "result": result,
          "collector": {"sha256": hashlib.sha256(script.read_bytes()).hexdigest(),
                        "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()},
          "method": "Retain two valid original software samples; retain every rejected original and supplemental sample. Original collector was interrupted after all raw samples when platform.win32_ver blocked in WMI; original summary absent. Reassert topmost without removing exposure checks. Same release binary, no new build."}
m.json_file(folder / "summary.json", report)
print(json.dumps(report, indent=2), flush=True)
m.require(result["complete"], "software observations remain incomplete")
