"""Repeat this fixed binary's native wake checks without replacing archived outputs."""
import ctypes as c
from ctypes import wintypes as w
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
assert sys.platform == "win32" and __debug__
EXE = ROOT / "target/reference/windows-2026-12-11-frame-requester/frame_request.exe"
EXPECTED = "0b0cfbcb57aabfa502ab14f4cf18cdc89947031a9bc633662f9ae2043f73de17"
assert sha256(EXE.read_bytes()).hexdigest() == EXPECTED
OUT = ROOT / "target/reference/frame-request-checks/native-retry"
OUT.mkdir(exist_ok=False)
WIN = runpy.run_path(str(ROOT / "scripts/check-native-view-windows.py"))
records = []
for backend in ("gpu", "software"):
    folder = OUT / backend
    folder.mkdir()
    observed = []
    with (folder / "stdout.txt").open("xb") as stdout, (folder / "stderr.txt").open("xb") as stderr:
        started = time.monotonic()
        app = subprocess.Popen([str(EXE), "--" + backend], cwd=ROOT,
                               stdout=stdout, stderr=stderr, stdin=subprocess.DEVNULL,
                               creationflags=subprocess.CREATE_NO_WINDOW)
        title = f"Apex FrameRequest/{app.pid}"
        while app.poll() is None and time.monotonic() - started < 15:
            hwnd = WIN["find"](None, title)
            if hwnd:
                pid = w.DWORD()
                owned = bool(WIN["owner"](hwnd, c.byref(pid)) and pid.value == app.pid)
                if owned and WIN["visible"](hwnd):
                    observed.append({"hwnd": int(hwnd), "pid": pid.value, "visible": True,
                                     "t_ms": (time.monotonic() - started) * 1000})
            time.sleep(0.01)
        if app.poll() is None:
            app.kill()
            app.wait()
        elapsed = (time.monotonic() - started) * 1000
    raw = (folder / "stdout.txt").read_text(encoding="utf-8")
    record = {"backend_requested": backend, "command": [str(EXE.relative_to(ROOT)), "--" + backend],
              "exit_code": app.returncode, "elapsed_ms": elapsed,
              "visible_owned_window_samples": observed, "stdout": raw,
              "binary_sha256": EXPECTED, "passed": app.returncode == 0 and bool(observed)
              and "PASS worker-wake callback-request before-deadline closed-weak-handle" in raw}
    (folder / "result.json").write_text(json.dumps(record, indent=2) + "\n",
                                       encoding="utf-8", newline="\n")
    records.append(record)
    print(backend, "exit=", app.returncode, "visible=", len(observed), "passed=", record["passed"])
assert sha256(EXE.read_bytes()).hexdigest() == EXPECTED
(OUT / "summary.json").write_text(json.dumps({"binary_sha256": EXPECTED, "records": records,
    "passed": all(record["passed"] for record in records), "performance_acceptance": False,
    "physical_scanout_verified": False}, indent=2) + "\n", encoding="utf-8", newline="\n")
assert all(record["passed"] for record in records), records
