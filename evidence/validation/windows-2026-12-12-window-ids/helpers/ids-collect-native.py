"""Run dynamic-window lifecycle and first-error cleanup on owned Windows processes."""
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
assert sys.platform == "win32" and __debug__ and len(sys.argv) == 2 and sys.argv[1].isdigit()
FROZEN = ROOT / "target/reference/windows-2026-12-12-window-ids"
identity = json.loads((FROZEN / "binary.json").read_bytes())
OUT = ROOT / f"target/reference/runtime-window-ids-checks/native-{int(sys.argv[1]):03d}"
OUT.mkdir(parents=True, exist_ok=False)
WIN = runpy.run_path(str(ROOT / "scripts/check-native-view-windows.py"))
callback_type = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
enumerate_windows = WIN["api"]("EnumWindows", w.BOOL, callback_type, w.LPARAM)
get_title = WIN["api"]("GetWindowTextW", c.c_int, w.HWND, w.LPWSTR, c.c_int)
records = []
for backend in ("gpu", "software"):
    for mode in ("lifecycle", "ready", "frame", "close-queue"):
        name = "multi_view" if mode == "lifecycle" else "multi_view_failure"
        exe = FROZEN / (name + ".exe")
        expected = identity["binaries"][name]["sha256"]
        assert sha256(exe.read_bytes()).hexdigest() == expected
        args = ["--" + backend] + ([] if mode == "lifecycle" else ["--" + mode])
        folder = OUT / (backend + "-" + mode)
        folder.mkdir()
        observed = {}
        with (folder / "stdout.txt").open("xb") as stdout, (folder / "stderr.txt").open("xb") as stderr:
            started = time.monotonic()
            app = subprocess.Popen([str(exe), *args], cwd=ROOT, stdout=stdout, stderr=stderr,
                                   stdin=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW)
            @callback_type
            def visit(hwnd, _parameter):
                pid = w.DWORD()
                if not (WIN["owner"](hwnd, c.byref(pid)) and pid.value == app.pid and WIN["visible"](hwnd)):
                    return True
                title = c.create_unicode_buffer(256)
                get_title(hwnd, title, len(title))
                if not title.value.startswith("Apex "):
                    return True
                key = str(int(hwnd))
                if key not in observed:
                    bounds = w.RECT()
                    if not WIN["client"](hwnd, c.byref(bounds)):
                        return True
                    dpi = WIN["get_dpi"](hwnd)
                    if not dpi or bounds.right <= 0 or bounds.bottom <= 0:
                        return True
                    observed[key] = {"hwnd": int(hwnd), "pid": pid.value, "title": title.value,
                                     "dpi": dpi, "client": [bounds.right, bounds.bottom],
                                     "samples": 0, "first_ms": (time.monotonic() - started) * 1000}
                observed[key]["samples"] += 1
                observed[key]["last_ms"] = (time.monotonic() - started) * 1000
                return True
            while app.poll() is None and time.monotonic() - started < 20:
                enumerate_windows(visit, 0)
                time.sleep(0.01)
            timed_out = app.poll() is None
            if timed_out:
                app.kill()
                app.wait()
        raw = (folder / "stdout.txt").read_text(encoding="utf-8")
        prefix = "PASS actual-two-windows" if mode == "lifecycle" else "PASS actual-dynamic-window"
        titles = {row["title"] for row in observed.values()}
        required = {"Apex multi-view first", "Apex multi-view second"} if mode == "lifecycle" else {"Apex failure first"}
        passed = app.returncode == 0 and not timed_out and required <= titles and prefix in raw
        record = {"backend_requested": backend, "mode": mode, "command": [str(exe.relative_to(ROOT)), *args],
                  "exit_code": app.returncode, "timed_out": timed_out, "binary_sha256": expected,
                  "visible_owned_windows": list(observed.values()), "passed": passed}
        (folder / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        records.append(record)
        print(folder.name, "exit=", app.returncode, "owned=", len(observed), "passed=", passed, flush=True)
        assert sha256(exe.read_bytes()).hexdigest() == expected
(OUT / "summary.json").write_text(json.dumps({"records": records,
    "passed": all(record["passed"] for record in records), "performance_acceptance": False,
    "physical_scanout_verified": False, "pixel_reference_verified": False}, indent=2) + "\n", encoding="utf-8")
assert all(record["passed"] for record in records), [(row["backend_requested"], row["mode"], row["exit_code"]) for row in records]
