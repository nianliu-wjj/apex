"""Observe fixed Fluent example windows; this is not pixel or frame-rate acceptance."""
import ctypes as c
from ctypes import wintypes as w
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import sys
import time

ROOT = Path.cwd().resolve()
assert (ROOT / "crates/apex-app/Cargo.toml").is_file()
assert sys.platform == "win32" and __debug__ and len(sys.argv) == 2 and sys.argv[1].isdigit()
FROZEN = ROOT / "target/reference/windows-2026-12-11-fluent-binding-v4"
EXE = FROZEN / "fluent_view.exe"
identity = json.loads((FROZEN / "binary.json").read_bytes())
EXPECTED = identity["sha256"]
assert len(EXPECTED) == 64 and sha256(EXE.read_bytes()).hexdigest() == EXPECTED
OUT = ROOT / f"target/reference/cpui-fluent-binding-checks/native-{int(sys.argv[1]):03d}"
OUT.mkdir(parents=True, exist_ok=False)
WIN = runpy.run_path(str(ROOT / "scripts/check-native-view-windows.py"))
records = []
for backend in ("gpu", "software"):
    for race in (False, True):
        args = ["--" + backend] + (["--register-race"] if race else [])
        folder = OUT / (backend + ("-register-race" if race else "-normal"))
        folder.mkdir()
        observed = []
        with (folder / "stdout.txt").open("xb") as stdout, (folder / "stderr.txt").open("xb") as stderr:
            started = time.monotonic()
            app = subprocess.Popen([str(EXE), *args], cwd=ROOT, stdout=stdout, stderr=stderr,
                                   stdin=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW)
            title = f"Apex FluentBinding/{str(race).lower()}/{app.pid}"
            while app.poll() is None and time.monotonic() - started < 15:
                hwnd = WIN["find"](None, title)
                if hwnd:
                    pid = w.DWORD()
                    if WIN["owner"](hwnd, c.byref(pid)) and pid.value == app.pid and WIN["visible"](hwnd):
                        observed.append({"hwnd": int(hwnd), "pid": pid.value, "visible": True,
                                         "t_ms": (time.monotonic() - started) * 1000})
                time.sleep(0.01)
            timed_out = app.poll() is None
            if timed_out:
                app.kill()
                app.wait()
        raw = (folder / "stdout.txt").read_text(encoding="utf-8")
        passed = app.returncode == 0 and bool(observed) and not timed_out and (
            "PASS tracked-message worker-locale worker-replacement register-race=" + str(race).lower()
            + " idle-200ms closed-weak-handle backend=" + ("Gpu" if backend == "gpu" else "Software")) in raw
        record = {"backend_requested": backend, "register_race": race,
                  "command": [str(EXE.relative_to(ROOT)), *args], "exit_code": app.returncode,
                  "elapsed_ms": (time.monotonic() - started) * 1000, "timed_out": timed_out,
                  "visible_owned_window_samples": observed, "binary_sha256": EXPECTED, "passed": passed}
        (folder / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        records.append(record)
        print(folder.name, "exit=", app.returncode, "visible=", len(observed), "passed=", passed, flush=True)
assert sha256(EXE.read_bytes()).hexdigest() == EXPECTED
(OUT / "summary.json").write_text(json.dumps({"binary_sha256": EXPECTED, "records": records,
    "passed": all(record["passed"] for record in records), "performance_acceptance": False,
    "physical_scanout_verified": False, "pixel_reference_verified": False}, indent=2) + "\n", encoding="utf-8")
assert all(record["passed"] for record in records), [(record["backend_requested"], record["register_race"], record["exit_code"]) for record in records]
