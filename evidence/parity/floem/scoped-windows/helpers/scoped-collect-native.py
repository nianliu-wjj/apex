"""Future Windows owned two-HWND functional collection; no FPS/pixel/scanout gate."""

import argparse
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
import time


def sha(data):
    return hashlib.sha256(data).hexdigest()


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def expected_label(logical, action, created=None, updated=None):
    def value(item):
        return "None" if item is None else f"Some({item})"
    return f"window {logical} action {action} created {value(created)} updated {value(updated)}"


def parse(raw, backend):
    labels = {1: [], 2: []}
    finals = {}
    errors = []
    for match in re.finditer(r'^present window=([12]) label=("(?:[^"\\]|\\.)*") created=', raw, re.MULTILINE):
        logical = int(match.group(1))
        label = json.loads(match.group(2))
        if not labels[logical] or labels[logical][-1] != label:
            labels[logical].append(label)
    for match in re.finditer(r'^final window=([12]) labels=(\[.*?\]) created=(\[[\d, ]*\]) updated=(\[[\d, ]*\]) frames=(\d+) gpu=(\d+) raw=(.+)$', raw, re.MULTILINE):
        logical = int(match.group(1))
        if logical in finals:
            errors.append(f"duplicate final window {logical}")
        finals[logical] = {
            "labels": json.loads(match.group(2)), "created": json.loads(match.group(3)),
            "updated": json.loads(match.group(4)), "frames": int(match.group(5)),
            "gpu_submissions": int(match.group(6)), "raw_frame_stats": match.group(7),
        }
    for logical in (1, 2):
        initial = expected_label(logical, 1)
        burst = expected_label(logical, 2, 4 if logical == 1 else 14, 8 if logical == 1 else 18)
        if initial not in labels[logical] or burst not in labels[logical]:
            errors.append(f"missing initial/burst mounted label {logical}")
        elif labels[logical].index(initial) >= labels[logical].index(burst):
            errors.append(f"out-of-order mounted labels {logical}")
        if logical not in finals:
            errors.append(f"missing final {logical}")
            continue
        final = finals[logical]
        if final["labels"] != labels[logical]:
            errors.append(f"final labels differ {logical}")
        expected_created = [3, 3, 4] if logical == 1 else [13, 13, 14, 15]
        expected_updated = [7, 7, 8] if logical == 1 else [17, 17, 18, 19, 19, 20]
        if final["created"] != expected_created or final["updated"] != expected_updated:
            errors.append(f"FIFO/equal writes differ {logical}")
        if final["frames"] <= 0 or ((backend == "gpu") != (final["gpu_submissions"] > 0)):
            errors.append(f"backend/counters differ {logical}")
        if f"late-rejected window={logical} payload=9" not in raw:
            errors.append(f"late sender rejection missing {logical}")
        if f"burst window={logical} requested=8" not in raw:
            errors.append(f"explicit burst missing {logical}")
    if not labels[2] or labels[2][-1] != expected_label(2, 3, 15, 20):
        errors.append("second window after-close label missing")
    if raw.find("closed window=1") < 0 or raw.find("closed window=2") <= raw.find("closed window=1"):
        errors.append("closure order missing or wrong")
    prefix = "PASS scoped-multi actual-two-windows pre-ready post-empty-sync non-clone-non-eq fifo-equal burst local-close second-continues late-rejected closed-weaks backend="
    if prefix + ("Gpu" if backend == "gpu" else "Software") not in raw:
        errors.append("final functional PASS missing")
    return {"labels": labels, "finals": finals, "errors": errors, "passed": not errors}


def observe(win, hwnd, logical, pid, started):
    owner = w.DWORD()
    bounds = w.RECT()
    valid = bool(hwnd and win["is_window"](hwnd))
    got_owner = bool(valid and win["owner"](hwnd, c.byref(owner)))
    got_client = bool(valid and win["client"](hwnd, c.byref(bounds)))
    dpi = int(win["get_dpi"](hwnd)) if valid else 0
    visible = bool(valid and win["visible"](hwnd))
    return {"logical_id": logical, "hwnd": int(hwnd or 0), "owner_pid": owner.value,
            "expected_pid": pid, "is_window": valid, "owner_query_ok": got_owner,
            "client_query_ok": got_client, "visible": visible, "dpi": dpi,
            "client": [bounds.right - bounds.left, bounds.bottom - bounds.top],
            "t_ms": (time.monotonic() - started) * 1000,
            "visible_owned": got_owner and owner.value == pid and got_client and visible
                             and dpi > 0 and bounds.right > bounds.left and bounds.bottom > bounds.top}


def collect_one(root, frozen, exe, identity, win, out, backend):
    folder = out / backend
    folder.mkdir(exist_ok=False)
    samples = []
    simultaneous = []
    remaining = []
    remembered = {}
    errors = []
    command = [str(exe), "--" + backend]
    started = time.monotonic()
    app = None
    killed = False
    before_cleanup_poll = None
    timed_out = False
    with (folder / "stdout.txt").open("xb") as stdout, (folder / "stderr.txt").open("xb") as stderr:
        try:
            app = subprocess.Popen(command, cwd=root, stdout=stdout, stderr=stderr,
                stdin=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW)
            while app.poll() is None and time.monotonic() - started < 25:
                row = []
                samples.append(row)
                for logical in (1, 2):
                    hwnd = win["find"](None, f"Apex ScopedMulti/{logical}/{app.pid}")
                    if hwnd:
                        remembered[logical] = hwnd
                    sample = observe(win, hwnd or remembered.get(logical), logical, app.pid, started)
                    row.append(sample)
                if all(sample["visible_owned"] for sample in row) and row[0]["hwnd"] != row[1]["hwnd"]:
                    simultaneous.append(row)
                if simultaneous and 1 in remembered and not row[0]["is_window"] and row[1]["visible_owned"]:
                    remaining.append(row)
                time.sleep(0.01)
            timed_out = app.poll() is None
        except Exception as error:
            errors.append({"type": type(error).__name__, "message": str(error)})
        finally:
            if app is not None:
                before_cleanup_poll = app.poll()
                if before_cleanup_poll is None:
                    killed = True
                    app.kill()
                app.wait()
    stdout_raw = (folder / "stdout.txt").read_bytes()
    try:
        parsed = parse(stdout_raw.decode("utf-8", errors="replace"), backend)
    except Exception as error:
        errors.append({"type": type(error).__name__, "message": str(error), "stage": "parse-stdout"})
        parsed = {"passed": False, "errors": ["stdout parser failed; raw retained"]}
    # Record all observations and cleanup before judging; collector failure is never functional pass.
    actual_sha = sha(exe.read_bytes())
    source_sha = sha((frozen / "source.json").read_bytes())
    passed = (app is not None and app.returncode == 0 and not timed_out and not killed and not errors
              and bool(simultaneous) and bool(remaining) and parsed["passed"]
              and actual_sha == identity["sha256"] and source_sha == identity["source_snapshot_sha256"])
    record = {"backend_requested": backend, "command": command, "pid": app.pid if app else None,
              "exit_code": app.returncode if app else None, "timed_out": timed_out,
              "cleanup_before_poll": before_cleanup_poll, "collector_killed_process": killed,
              "errors": errors, "samples": samples, "distinct_simultaneous_hwnd_samples": simultaneous,
              "first_destroyed_second_visible_samples": remaining, "stdout_sha256": sha(stdout_raw),
              "stderr_sha256": sha((folder / "stderr.txt").read_bytes()), "parsed": parsed,
              "binary_sha256_before": identity["sha256"], "binary_sha256_after": actual_sha,
              "source_snapshot_sha256_after": source_sha,
              "elapsed_ms": (time.monotonic() - started) * 1000, "passed": passed,
              "performance_acceptance": False, "physical_scanout_verified": False,
              "pixel_reference_verified": False}
    (folder / "result.json").write_bytes((json.dumps(record, indent=2) + "\n").encode())
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frozen", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    require(sys.platform == "win32", "Windows native collector only")
    root = Path.cwd().resolve()
    frozen, out = args.frozen.resolve(), args.output.resolve()
    require(frozen.is_relative_to(root) and out.is_relative_to(root), "workspace paths required")
    exe = frozen / "scoped_multi_view.exe"
    identity = json.loads((frozen / "binary.json").read_bytes())
    helper = root / "scripts/check-native-view-windows.py"
    require(sha(exe.read_bytes()) == identity["sha256"] and exe.stat().st_size == identity["bytes"], "frozen EXE identity")
    require(sha(helper.read_bytes()) == identity["win32_helper_sha256"], "frozen Win32 helper identity")
    require(sha((frozen / "source.json").read_bytes()) == identity["source_snapshot_sha256"], "frozen source identity")
    out.mkdir(parents=True, exist_ok=False)
    win = runpy.run_path(str(helper))
    records = [collect_one(root, frozen, exe, identity, win, out, backend) for backend in ("gpu", "software")]
    summary = {"records": records, "passed": all(record["passed"] for record in records),
               "collector_sha256": sha(Path(__file__).read_bytes()),
               "performance_acceptance": False, "physical_scanout_verified": False,
               "pixel_reference_verified": False}
    (out / "summary.json").write_bytes((json.dumps(summary, indent=2) + "\n").encode())
    print(json.dumps({"passed": summary["passed"], "records": [
        {"backend": record["backend_requested"], "exit": record["exit_code"],
         "passed": record["passed"], "simultaneous": len(record["distinct_simultaneous_hwnd_samples"]),
         "remaining_second": len(record["first_destroyed_second_visible_samples"])} for record in records
    ]}, indent=2))
    require(summary["passed"], "functional native collection failed; all raw records preserved")


if __name__ == "__main__":
    main()
