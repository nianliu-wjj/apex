"""Two samples per backend diagnose a fresh build; never count as formal five-run acceptance."""
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[2]
assert len(sys.argv) == 4, "EXE OUTPUT BUILD_IDENTITY_JSON"
executable = Path(sys.argv[1]).resolve()
folder = Path(sys.argv[2]).resolve()
build = json.loads(Path(sys.argv[3]).read_text(encoding="utf-8"))
assert executable.is_relative_to(root / "target") and executable.name == "apex-workbench.exe"
assert folder.is_relative_to(root / "target/winc-windows")
assert build["binary"]["sha256"] == hashlib.sha256(executable.read_bytes()).hexdigest()
assert build["binary"]["bytes"] == executable.stat().st_size
script = root / "scripts/measure-winc-windows.py"
spec = importlib.util.spec_from_file_location("measure", script)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
m.RELEASE = executable.parent
folder.mkdir(parents=True, exist_ok=False)
digest = hashlib.sha256(executable.read_bytes()).hexdigest()
m.checked(m.api("user32", "SetProcessDpiAwarenessContext", m.w.BOOL, m.w.HANDLE)(m.ct.c_void_p(-4)))
results = {}
for backend in ("gpu", "software"):
    samples, rejected = [], []
    for attempt in range(1, 5):
        row = m.cadence_sample(folder, backend, attempt, [1620, 1110], 120, True, "Table")
        (rejected if "rejected" in row else samples).append(row)
        if len(samples) == 2:
            break
    results[backend] = {"samples": samples, "rejected": rejected,
                        "diagnostic_complete": len(samples) == 2,
                        "diagnostic_all_budgets_met": len(samples) == 2
                        and all(row["cadence_budget_met"] for row in samples),
                        "formal_five_run_acceptance": False}
m.require(hashlib.sha256(executable.read_bytes()).hexdigest() == digest, "binary changed")
report = {"scope": "Two valid native submission samples per backend, diagnostic only; no physical scanout/input/full acceptance",
          "target_hz": 120, "vsync": True, "scenario": "Table", "client_px": [1620, 1110],
          "build_identity": build, "environment": m.windows_environment(), "results": results,
          "collector": {"path": script.relative_to(root).as_posix(),
                        "sha256": hashlib.sha256(script.read_bytes()).hexdigest()},
          "source_at_measurement": {
              "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
              "tracked_changes": subprocess.check_output(["git", "status", "--short", "--untracked-files=no"],
                                                         cwd=root, text=True).splitlines()}}
m.json_file(folder / "summary.json", report)
print(json.dumps(report, indent=2), flush=True)
m.require(all(row["diagnostic_complete"] for row in results.values()), "incomplete diagnostic observations")
