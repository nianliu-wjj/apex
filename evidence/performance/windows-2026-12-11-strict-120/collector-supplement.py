"""Collect native Windows release observations, not an automatic Winc pass."""

import argparse
from contextlib import contextmanager
import ctypes as ct
from ctypes import wintypes as w
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import math
import os
import platform
import re
from pathlib import Path
import subprocess as sp
import sys
import time

ROOT = Path(__file__).resolve().parent.parent
RELEASE = ROOT / "target/release"
N = 5
ENV = {key: value for key, value in os.environ.items() if key.upper() != "APEX_LOG"}
POINTS = ((8, 6), (40, 6), (85, 6), (6, 17), (46, 22), (6, 43), (85, 43), (88, 72))


def api(dll, name, result, *args):
    fn = getattr(ct.WinDLL(dll, use_last_error=True), name)
    fn.restype, fn.argtypes = result, args
    return fn


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def checked(result):
    if not result:
        raise ct.WinError(ct.get_last_error())
    return result


class Counters(ct.Structure):
    _fields_ = [("cb", w.DWORD), ("faults", w.DWORD), ("peak", ct.c_size_t),
                ("rss", ct.c_size_t), ("pools_and_commit", ct.c_size_t * 7)]


open_process = api("kernel32", "OpenProcess", w.HANDLE, w.DWORD, w.BOOL, w.DWORD)
close_handle = api("kernel32", "CloseHandle", w.BOOL, w.HANDLE)
process_memory = api("psapi", "GetProcessMemoryInfo", w.BOOL, w.HANDLE, ct.POINTER(Counters), w.DWORD)


def memory(pid):
    handle = checked(open_process(0x0400 | 0x0010, False, pid))
    try:
        result = Counters()
        result.cb = ct.sizeof(result)
        checked(process_memory(handle, ct.byref(result), result.cb))
        require(0 < result.rss <= result.peak, "invalid working-set counters")
        return {"rss_bytes": result.rss, "peak_rss_bytes": result.peak}
    finally:
        close_handle(handle)


@contextmanager
def child(args, folder, name, probe=False):
    with (folder / f"{name}.log").open("xb") as err:
        start = time.perf_counter_ns()
        with sp.Popen(args, cwd=ROOT, env=ENV, stdin=sp.PIPE if probe else sp.DEVNULL,
                      stdout=sp.PIPE if probe else sp.DEVNULL, stderr=err,
                      creationflags=sp.CREATE_NO_WINDOW) as proc:
            try:
                yield proc, start
            finally:
                if proc.poll() is None:
                    proc.kill()


def ms(start, end):
    return (end - start) / 1_000_000


def json_file(path, value):
    with path.open("x", encoding="utf-8") as out:
        json.dump(value, out, indent=2, ensure_ascii=False)
        out.write("\n")


def stats(rows, keys):
    require(len(rows) == N, "exactly five samples required")
    result = {}
    for key in keys:
        values = sorted(row[key] for row in rows)
        result[key] = {f"p{p}": values[math.ceil(N * p / 100) - 1] for p in (50, 95)}
    return result


class Desktop:
    callback = ct.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    enum_windows = api("user32", "EnumWindows", w.BOOL, callback, w.LPARAM)
    window_pid = api("user32", "GetWindowThreadProcessId", w.DWORD, w.HWND, ct.POINTER(w.DWORD))
    visible = api("user32", "IsWindowVisible", w.BOOL, w.HWND)
    title = api("user32", "GetWindowTextW", ct.c_int, w.HWND, w.LPWSTR, ct.c_int)
    client_rect = api("user32", "GetClientRect", w.BOOL, w.HWND, ct.POINTER(w.RECT))
    client_origin = api("user32", "ClientToScreen", w.BOOL, w.HWND, ct.POINTER(w.POINT))
    dpi = api("user32", "GetDpiForWindow", w.UINT, w.HWND)
    window_style = api("user32", "GetWindowLongW", w.LONG, w.HWND, ct.c_int)
    window_at = api("user32", "WindowFromPoint", w.HWND, w.POINT)
    get_dc = api("user32", "GetDC", w.HDC, w.HWND)
    release_dc = api("user32", "ReleaseDC", ct.c_int, w.HWND, w.HDC)
    pixel = api("gdi32", "GetPixel", w.DWORD, w.HDC, ct.c_int, ct.c_int)
    post = api("user32", "PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
    set_pos = api("user32", "SetWindowPos", w.BOOL, w.HWND, w.HWND, ct.c_int, ct.c_int,
                  ct.c_int, ct.c_int, w.UINT)
    scan_code = api("user32", "MapVirtualKeyW", w.UINT, w.UINT, w.UINT)

    @classmethod
    def key(cls, window, key):
        scan = cls.scan_code(key, 0)
        require(scan, "virtual key has no scan code")
        checked(cls.post(window, 0x0100, key, 1 | scan << 16))  # WM_KEYDOWN
        checked(cls.post(window, 0x0101, key, 0xC0000001 | scan << 16))  # WM_KEYUP

    @classmethod
    def canvas_color(cls, window):
        point = w.POINT(1, 1)  # The Workbench root canvas, outside its 12 px content padding.
        checked(cls.client_origin(window, ct.byref(point)))
        require(cls.window_at(point) == window, "canvas sample is occluded")
        dc = checked(cls.get_dc(None))
        try:
            color = cls.pixel(dc, point.x, point.y)
        finally:
            cls.release_dc(None, dc)
        require(color != 0xFFFFFFFF and cls.window_at(point) == window, "invalid canvas sample")
        return color

    @classmethod
    def expose(cls, window):
        # Topmost only for this owned benchmark window; don't move it or steal focus.
        checked(cls.set_pos(window, w.HWND(-1), 0, 0, 0, 0, 0x0213))

    @classmethod
    def ensure_exposed(cls, window):
        # The initial native show can undo a request made during window creation.
        if cls.window_style(window, -20) & 0x0008:  # GWL_EXSTYLE / WS_EX_TOPMOST
            return False
        cls.expose(window)
        return True

    @classmethod
    def window(cls, pid):
        windows = []

        @cls.callback
        def visit(window, _):
            owner = w.DWORD()
            cls.window_pid(window, ct.byref(owner))
            if owner.value == pid and cls.visible(window):
                title = ct.create_unicode_buffer(128)
                cls.title(window, title, len(title))
                if title.value.startswith("Apex Workbench · "):
                    windows.append(window)
            return True

        checked(cls.enum_windows(visit, 0))
        require(len(windows) <= 1, "ambiguous Apex window")
        return windows[0] if windows else None

    @classmethod
    def screen_points(cls, window):
        rect, origin = w.RECT(), w.POINT()
        checked(cls.client_rect(window, ct.byref(rect)))
        checked(cls.client_origin(window, ct.byref(origin)))
        pixels = [w.POINT(origin.x + rect.right * x // 100, origin.y + rect.bottom * y // 100)
                  for x, y in POINTS]
        return pixels, [rect.right, rect.bottom]

    @classmethod
    def pixels(cls, window):
        pixels, size = cls.screen_points(window)
        if any(cls.window_at(point) != window for point in pixels):
            return None
        dc = checked(cls.get_dc(None))
        try:
            colors = [cls.pixel(dc, point.x, point.y) for point in pixels]
        finally:
            cls.release_dc(None, dc)
        if 0xFFFFFFFF in colors or any(cls.window_at(point) != window for point in pixels):
            return None
        return {"client_px": size, "dpi": cls.dpi(window), "colors_bgr": colors}


def idle_counters(log, hold_ms):
    settled = re.findall(r"^(\d+) INFO apex\.workbench\.telemetry .*zero-idle standby.*"
                         r"total_frames=(\d+) gpu_submissions=(\d+)$", log, re.M)
    close = re.findall(r"^(\d+) INFO apex\.platform .*window close requested$", log, re.M)
    final = re.findall(r"^(\d+) INFO apex\.workbench\.cli .*Workbench exited cleanly "
                       r"frames=(\d+) gpu_submissions=(\d+)$", log, re.M)
    require(len(settled) == len(close) == len(final) == 1, "need one idle HUD, close and exit event")
    settled_ms, frames, submissions = map(int, settled[0])
    close_ms = int(close[0])
    exited_ms, exit_frames, exit_submissions = map(int, final[0])
    require(settled_ms <= close_ms <= exited_ms and frames <= exit_frames and submissions <= exit_submissions,
            "out-of-order idle trace timestamps or counters")
    delta_frames, delta_submissions = exit_frames - frames, exit_submissions - submissions
    elapsed = close_ms - settled_ms
    return {"idle_after_hud_ms": elapsed, "screen_match_to_close_ms": hold_ms,
            "settled_frames": frames, "settled_gpu_submissions": submissions,
            "exit_frames": exit_frames, "exit_gpu_submissions": exit_submissions,
            "idle_frames": delta_frames, "idle_gpu_submissions": delta_submissions,
            "idle_passed": min(elapsed, hold_ms) >= 10_000 and delta_frames == delta_submissions == 0}


def startup(folder, backend, run, reference=None):
    name = f"{backend}-{run}"
    args = [RELEASE / "apex-workbench.exe", f"--{backend}", "--idle"]
    with child(args, folder, name) as (proc, start):
        last_wrong = None
        window = None
        while ms(start, time.perf_counter_ns()) < 15_000 and proc.poll() is None:
            if window is None:
                window = Desktop.window(proc.pid)
            if window:
                Desktop.ensure_exposed(window)
            before = time.perf_counter_ns()
            pixels = Desktop.pixels(window) if window else None
            after = time.perf_counter_ns()
            if pixels is not None and reference is None:
                time.sleep(1)
                pixels = Desktop.pixels(window)
                require(pixels and pixels["dpi"] and len(set(pixels["colors_bgr"])) >= 2,
                        "calibration needs a visible, rendered window with multiple colors")
                time.sleep(0.1)
                require(Desktop.pixels(window) == pixels, "unstable calibration pixels")
                row = pixels
                break
            if reference is not None and pixels == reference:
                row = {"first_match_ms": ms(start, after), "sample_ms": ms(before, after),
                       "last_sample_without_match_ms": last_wrong, **memory(proc.pid)}
                time.sleep(12)  # Leave at least 10 seconds after the final HUD, checked in the trace.
                break
            if pixels:
                last_wrong = ms(start, after)
            time.sleep(0.001)
        else:
            raise RuntimeError(
                f"{name}: no exposed Workbench client matched the rendered frame "
                f"(window={window}, exit={proc.poll()}, last_nonmatching_ms={last_wrong})"
            )
        require(Desktop.window(proc.pid) == window, "window no longer belongs to the launched process")
        close_requested = time.perf_counter_ns()
        checked(Desktop.post(window, 0x0010, 0, 0))  # WM_CLOSE, only to the owned window.
        require(proc.wait(timeout=10) == 0, f"{name}: Workbench failed to close normally")
    log = (folder / f"{name}.log").read_text(encoding="utf-8")
    require(re.search(rf"First workbench frame presented backend={backend.capitalize()}\b", log),
            f"{name}: renderer/first present missing in lifecycle trace")
    if reference is not None:
        row.update(idle_counters(log, ms(after, close_requested)))
    json_file(folder / f"{name}.json", row)
    return row


def cadence_budget_met(row, target_hz):
    fps, interval = row["fps"], row["cadence_p95_ms"]
    return (row["effective_hz"] == target_hz and math.isfinite(fps) and math.isfinite(interval)
            and fps >= 0.9 * target_hz and 0 < interval <= 1000 / target_hz
            and row["max_consecutive_late_intervals"] in (0, 1))


def cadence_sample(folder, backend, attempt, extent, target_hz=165, vsync=True, scenario="Table"):
    require(scenario in ("Table", "Stress"), "unknown native benchmark scenario")
    name = f"{backend}-{attempt}"
    args = [RELEASE / "apex-workbench.exe", f"--{backend}",
            "--benchmark-table" if scenario == "Table" else "--benchmark",
            "--target-fps", str(target_hz)]
    if not vsync:
        args.append("--no-vsync")
    row = {"attempt": attempt, "requested_hz": target_hz, "vsync": vsync, "scenario": scenario,
           "expose_checks": 0, "occluded_checks": 0, "topmost_requests": 0, "extents_px": []}
    try:
        with child(args, folder, name) as (proc, start):
            window = None
            while proc.poll() is None and ms(start, time.perf_counter_ns()) < 15_000:
                window = Desktop.window(proc.pid)
                if window:
                    break
                time.sleep(0.01)
            require(window, "no native window")
            while proc.poll() is None and ms(start, time.perf_counter_ns()) < 90_000:
                try:
                    row["topmost_requests"] += int(Desktop.ensure_exposed(window))
                    points, size = Desktop.screen_points(window)
                except OSError:  # The timed benchmark closes its own window.
                    break
                row["expose_checks"] += 1
                row["occluded_checks"] += int(any(Desktop.window_at(point) != window for point in points))
                if size not in row["extents_px"]:
                    row["extents_px"].append(size)
                time.sleep(0.5)
            row["exit_code"] = proc.wait(timeout=5)
        log = (folder / f"{name}.log").read_text(encoding="utf-8")
        line = next((line for line in log.splitlines() if "Completed 60s native benchmark" in line), "")
        require("debug=false" in line and f"scenario={scenario}" in line, "no matching native release scenario")
        fields = dict(re.findall(r"(\w+)=([\w.]+)", line))
        keys = ("effective_hz", "seconds", "fps", "gpu_frames", "scrolled_frames", "cadence_p95_ms",
                "render_p95_ms", "prepare_p95_ms", "present_p95_ms", "max_consecutive_late_intervals")
        row.update({key: float(fields[key]) for key in keys})
        require(all(math.isfinite(row[key]) and row[key] >= 0 for key in keys),
                "nonfinite or negative native observation")
        row["workbench_internal_pass"] = fields["passed"] == "true"
        require((row["gpu_frames"] > 0) == (backend == "gpu"), "unexpected renderer")
        monitors = re.findall(r"Workbench desktop window ready.*monitor_hz=Some\((\d+)\)", log)
        require(monitors and len(set(monitors)) == 1, "missing or changing monitor refresh rate")
        row["monitor_hz"] = int(monitors[0])
        require(row["effective_hz"] == target_hz, "monitor capped the requested refresh rate")
        row["cadence_budget_met"] = cadence_budget_met(row, target_hz)
        require(row["seconds"] >= 60 and (scenario != "Table" or row["scrolled_frames"] > 0),
                "short or stationary table sample")
        require(row["extents_px"] == [extent], "client resized or did not match calibration")
        require(row["expose_checks"] >= 100 and not row["occluded_checks"], "window exposure not verified")
        budget_failure = (not row["workbench_internal_pass"]
                          and "Native release benchmark exceeded a performance budget" in log)
        require(row["exit_code"] == 0 or (row["exit_code"] == 1 and budget_failure),
                "native process exited with an unexpected error")
    except (RuntimeError, OSError, sp.TimeoutExpired, KeyError) as error:
        row["rejected"] = str(error)
        print(f"{name}: rejected ({error})", flush=True)
    else:
        print(f"{name}: {row['fps']:.3f} presents/s; p95 cadence {row['cadence_p95_ms']:.3f} ms", flush=True)
    json_file(folder / f"{name}.json", row)
    return row


def cadence(folder, extent, target_hz=165, vsync=True, scenario="Table"):
    results = {}
    for backend in ("gpu", "software"):
        samples, rejected = [], []
        for attempt in range(1, N + 3):
            row = cadence_sample(folder, backend, attempt, extent, target_hz, vsync, scenario)
            (rejected if "rejected" in row else samples).append(row)
            if len(samples) == N:
                break
        results[backend] = {"samples": samples, "rejected": rejected, "complete": len(samples) == N,
                            "cadence_all_samples_passed": len(samples) == N
                            and all(row["cadence_budget_met"] for row in samples),
                            "workbench_all_samples_passed": len(samples) == N
                            and all(row["workbench_internal_pass"] for row in samples)}
        if len(samples) == N:
            results[backend].update(stats(samples, ("fps", "cadence_p95_ms", "render_p95_ms")))
    return {"scope": "native present callbacks during table scroll or animated 256-card stress; "
                     "not scanout, no input/photodiode",
            "scenario": scenario, "target_hz": target_hz, "vsync": vsync,
            "client_px": extent, "results": results}


def theme_change(window, previous, expected=None):
    start = time.perf_counter_ns()
    Desktop.key(window, 0x20)  # Space activates the theme button on keyup.
    last_wrong = None
    while ms(start, time.perf_counter_ns()) < 5_000:
        before = time.perf_counter_ns()
        color = Desktop.canvas_color(window)
        after = time.perf_counter_ns()
        if color != previous and (expected is None or color == expected):
            return {"first_match_ms": ms(start, after), "sample_ms": ms(before, after),
                    "last_sample_without_match_ms": last_wrong, "color_bgr": color}
        last_wrong = ms(start, after)
        time.sleep(0.001)
    raise RuntimeError("theme key did not produce the expected canvas color within 5 seconds")


def input_sample(folder, backend, run, target_hz=165, vsync=True):
    name = f"{backend}-{run}"
    row = {"run": run, "requested_hz": target_hz, "vsync": vsync}
    args = [RELEASE / "apex-workbench.exe", f"--{backend}", "--idle", "--target-fps", str(target_hz)]
    if not vsync:
        args.append("--no-vsync")
    try:
        with child(args, folder, name) as (proc, start):
            window = None
            reference = None
            while proc.poll() is None and ms(start, time.perf_counter_ns()) < 15_000:
                if window is None:
                    window = Desktop.window(proc.pid)
                if window:
                    Desktop.ensure_exposed(window)
                    pixels = Desktop.pixels(window)
                    if pixels and len(set(pixels["colors_bgr"])) >= 2 and ms(start, time.perf_counter_ns()) >= 2_000:
                        time.sleep(0.1)
                        if Desktop.pixels(window) == pixels:
                            reference = pixels
                            break
                time.sleep(0.01)
            require(reference, "no stable, exposed rendered frame within 15 seconds")
            original = Desktop.canvas_color(window)
            # Header focus order: mode, six refresh rates, then the theme button.
            for _ in range(8):
                Desktop.key(window, 0x09)
            time.sleep(0.1)
            changed = theme_change(window, original)["color_bgr"]
            time.sleep(0.1)
            require(Desktop.canvas_color(window) == changed, "unstable alternate theme")
            theme_change(window, changed, original)
            time.sleep(0.1)
            require(Desktop.canvas_color(window) == original, "theme calibration did not restore canvas")
            row.update({"reference": reference, "theme_colors_bgr": [original, changed], "samples": []})
            for index in range(100):
                previous, expected = (original, changed) if index % 2 == 0 else (changed, original)
                require(Desktop.window(proc.pid) == window and Desktop.canvas_color(window) == previous,
                        "window ownership or prior theme changed")
                sample = theme_change(window, previous, expected)
                row["samples"].append(sample)
                time.sleep(0.05)
                require(Desktop.canvas_color(window) == expected, "theme changed after first matching sample")
            values = sorted(sample["first_match_ms"] for sample in row["samples"])
            row["input_ms"] = {"p50": values[49], "p95": values[94], "p99": values[98]}
            row["sampling_p95_ms"] = sorted(sample["sample_ms"] for sample in row["samples"])[94]
            row.update(memory(proc.pid))
            checked(Desktop.post(window, 0x0010, 0, 0))
            require(proc.wait(timeout=10) == 0, "input sample did not close normally")
        log = (folder / f"{name}.log").read_text(encoding="utf-8")
        require(re.search(rf"First workbench frame presented backend={backend.capitalize()}\b", log),
                "renderer/first present missing in lifecycle trace")
        require(len(re.findall(r"User toggled theme theme=", log)) == 102,
                "theme trace does not match two calibration and 100 observed changes")
        monitors = re.findall(r"Workbench desktop window ready.*monitor_hz=Some\((\d+)\)", log)
        require(monitors and len(set(monitors)) == 1, "missing or changing monitor refresh rate")
        row["monitor_hz"] = int(monitors[0])
        rates = re.findall(r"Workbench desktop window ready.*effective_hz=(\d+)", log)
        require(rates and len(set(rates)) == 1, "missing or changing effective refresh rate")
        row["effective_hz"] = int(rates[0])
        require(row["effective_hz"] == target_hz, "monitor capped the requested refresh rate")
    except (RuntimeError, OSError, sp.TimeoutExpired) as error:
        row["rejected"] = str(error)
        print(f"{name}: rejected ({error})", flush=True)
    else:
        print(f"{name}: queued key to canvas p95 {row['input_ms']['p95']:.3f} ms", flush=True)
    json_file(folder / f"{name}.json", row)
    return row


def input_latency(folder, target_hz=165, vsync=True):
    results = {}
    for backend in ("software", "gpu"):
        rows = [input_sample(folder, backend, run, target_hz, vsync) for run in range(1, N + 1)]
        results[backend] = {"samples": rows, "complete": all("rejected" not in row for row in rows)}
    return {"scope": "posted keyboard messages to matching composited canvas, QPC upper bound; "
                     "excludes input device, physical scanout and photodiode; no full latency pass",
            "scenario": "idle Workbench theme toggle, 100 changes per process, five fresh processes per backend",
            "target_hz": target_hz, "vsync": vsync, "results": results}


def fixture(directory, size, runs):
    path = directory / f"fixture-v1-{size}.txt"
    require(sum(length * count for length, count in runs) == size, "fixture specification mismatch")
    digest = hashlib.sha256()
    fresh = not path.exists()
    with path.open("xb" if fresh else "rb") as file:
        def part(data):
            digest.update(data)
            if fresh:
                file.write(data)
            else:
                require(file.read(len(data)) == data, f"{path}: fixture bytes changed")

        for index, (length, count) in enumerate(runs):
            if index == 0:
                part(b"apex-winc-first ".ljust(length - 1, b"F") + b"\n")
                count -= 1
            last = index == len(runs) - 1
            count -= int(last)
            line = b"apex-winc-line ".ljust(length - 1, b"X") + b"\n"
            blocks, remain = divmod(count, 32_768)
            block = line * 32_768
            for _ in range(blocks):
                part(block)
            part(line * remain)
            if last:
                part(b"apex-winc-tail ".ljust(length - 1, b"T") + b"\n")
    require(path.stat().st_size == size, f"{path}: fixture length changed")
    return path, digest.hexdigest()


def files(folder, mode):
    directory = folder.parent / "fixtures"
    directory.mkdir(exist_ok=True)
    metrics = ("index_ms", "first_read_ms", "rss_bytes", "peak_rss_bytes")
    if mode == "progressive":
        metrics = ("open_ms", "first_viewport_ms", "viewport_rss_bytes", "viewport_peak_rss_bytes",
                   "index_ms", "rss_bytes", "peak_rss_bytes")
    elif mode == "edit":
        metrics = ("open_ms", "first_viewport_ms", "first_edit_ms", "rss_bytes", "peak_rss_bytes")
    for size, runs in ((100_000_000, ((100, 1_000_000),)),
                       (3_900_000_000, ((95, 36_000_000), (96, 5_000_000)))):
        path, digest = fixture(directory, size, runs)
        lines = sum(count for _, count in runs)
        rows = []
        for run in range(1, N + 1):
            name = f"{size}-{run}"
            args = [RELEASE / "examples/large_text_probe.exe"]
            if mode:
                args.append(f"--{mode}")
            args.append(path)
            with ThreadPoolExecutor(max_workers=1) as reader, child(args, folder, name, probe=True) as (proc, _):
                raw = reader.submit(proc.stdout.readline).result(timeout=120)
                require(raw, f"{name}: missing probe output")
                row = json.loads(raw)
                if mode == "progressive":
                    require(row["rows"] == 32 and row["indexed_bytes_before"] == 0,
                            "first viewport was incomplete or built an index")
                    row.update({f"viewport_{key}": value for key, value in memory(proc.pid).items()})
                    proc.stdin.write(b"\n")
                    proc.stdin.flush()
                    raw = reader.submit(proc.stdout.readline).result(timeout=120)
                    require(raw, f"{name}: missing completed index")
                    row.update(json.loads(raw))
                    require(row["indexed_bytes_after"] == size, "index did not cover the fixture")
                if mode == "edit":
                    require(row["source_bytes"] == size and row["edited_bytes"] == size + 8
                            and row["window_bytes"] == 4096 and row["complete_rows"] >= 32,
                            "incomplete first page or wrong byte length after edit")
                    require(0 <= row["open_ms"] <= row["first_viewport_ms"] <= row["first_edit_ms"],
                            "unordered edit probe times")
                else:
                    require(row["lines"] == lines, "wrong line count")
                row.update(memory(proc.pid))
                proc.stdin.write(b"\n")
                proc.stdin.flush()
                require(proc.wait(timeout=5) == 0, f"{name}: file probe failed")
            row["run"] = run
            json_file(folder / f"{name}.json", row)
            rows.append(row)
        yield {"file": path.name, "bytes": size, "sha256": digest, "lines": lines, "samples": rows,
               **stats(rows, metrics)}


def windows_environment():
    # Python 3.14 platform.win32_ver/machine/processor may block in WMI.
    version = sys.getwindowsversion()
    return {"windows": {"major": version.major, "minor": version.minor, "build": version.build,
                        "service_pack": version.service_pack},
            "architecture": os.environ.get("PROCESSOR_ARCHITEW6432")
            or os.environ.get("PROCESSOR_ARCHITECTURE", ""),
            "processor": os.environ.get("PROCESSOR_IDENTIFIER", ""),
            "python": platform.python_version(), "source": "sys.getwindowsversion and process environment"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("startup", "files", "cadence", "input"))
    parser.add_argument("output", type=Path, help="new output directory under target/winc-windows")
    parser.add_argument("--client-px", type=int, nargs=2, metavar=("WIDTH", "HEIGHT"),
                        help="fixed physical client extent for cadence")
    parser.add_argument("--target-hz", type=int, choices=(120, 144, 165, 180),
                        help="requested cadence/input tier (default: 165 Hz)")
    parser.add_argument("--no-vsync", action="store_true",
                        help="measure uncapped native submissions; record physical monitor separately")
    parser.add_argument("--scenario", choices=("table", "stress"),
                        help="cadence scene: scrolling table (default) or animated 256 cards")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--progressive", dest="file_mode", action="store_const", const="progressive",
                      help="measure 32 rows before indexing")
    mode.add_argument("--edit", dest="file_mode", action="store_const", const="edit",
                      help="measure a bounded page and first kernel edit, not rendered readiness")
    args = parser.parse_args()
    if args.file_mode and args.phase != "files":
        parser.error("--progressive/--edit apply to files only")
    if (args.target_hz or args.no_vsync) and args.phase not in ("cadence", "input"):
        parser.error("--target-hz/--no-vsync apply to cadence/input only")
    if args.scenario and args.phase != "cadence":
        parser.error("--scenario applies to cadence only")
    if args.phase == "cadence" and (not args.client_px or min(args.client_px) <= 0):
        parser.error("cadence requires positive --client-px WIDTH HEIGHT")
    executable = RELEASE / ("examples/large_text_probe.exe" if args.phase == "files" else "apex-workbench.exe")
    binary = {"path": str(executable.relative_to(ROOT)), "bytes": executable.stat().st_size,
              "sha256": hashlib.sha256(executable.read_bytes()).hexdigest()}
    folder = args.output.resolve()
    require(folder.is_relative_to(ROOT / "target/winc-windows"), "output must stay in benchmark directory")
    folder.mkdir(parents=True, exist_ok=False)
    assert stats([{"n": n} for n in (9, 1, 3, 5, 7)], ("n",)) == {"n": {"p50": 5, "p95": 9}}
    for hz in (120, 144, 165, 180):
        row = {"effective_hz": hz, "fps": 0.9 * hz, "cadence_p95_ms": 1000 / hz,
               "max_consecutive_late_intervals": 0}
        assert cadence_budget_met(row, hz)
        assert not cadence_budget_met({**row, "fps": math.nextafter(row["fps"], 0)}, hz)
        assert not cadence_budget_met({**row, "cadence_p95_ms": math.nextafter(1000 / hz, math.inf)}, hz)
        assert cadence_budget_met({**row, "max_consecutive_late_intervals": 1}, hz)
        assert not cadence_budget_met({**row, "max_consecutive_late_intervals": 2}, hz)
    if args.phase != "files":
        set_dpi = api("user32", "SetProcessDpiAwarenessContext", w.BOOL, w.HANDLE)
        checked(set_dpi(ct.c_void_p(-4)))  # Per Monitor v2, includes DWM screen coordinates.
    if args.phase == "startup":
        results = {}
        for backend in ("software", "gpu"):
            reference = startup(folder, backend, "calibration")
            rows = [startup(folder, backend, run, reference) for run in range(1, N + 1)]
            results[backend] = {"points_percent": POINTS, "reference": reference, "samples": rows,
                                "idle_all_samples_passed": all(row["idle_passed"] for row in rows),
                                **stats(rows, ("first_match_ms", "rss_bytes", "peak_rss_bytes",
                                               "idle_after_hud_ms", "idle_frames", "idle_gpu_submissions"))}
        report = {"cache": "fresh processes after calibration; OS cache warmed, not reboot cold",
                  "clock": "QPC to first matching composited screen sample, upper bound",
                  "exposure": "owned window placed topmost with no focus change", "results": results}
    elif args.phase == "cadence":
        report = cadence(folder, args.client_px, args.target_hz or 165, not args.no_vsync,
                         (args.scenario or "table").title())
    elif args.phase == "input":
        report = input_latency(folder, args.target_hz or 165, not args.no_vsync)
    else:
        scopes = {None: "read-only index and first row, not editable or rendered",
                  "progressive": "32 read-only rows before indexing, then full index; not editable or rendered",
                  "edit": "first 4096 source bytes and in-memory edit/readback; no window, index or durable save"}
        report = {"cache": "fresh process each run, fixtures just written or verified; OS cache not flushed",
                  "scope": scopes[args.file_mode], "results": list(files(folder, args.file_mode))}
    require(executable.stat().st_size == binary["bytes"]
            and hashlib.sha256(executable.read_bytes()).hexdigest() == binary["sha256"],
            "benchmark executable changed during measurement")
    report["binary"] = binary
    report["environment"] = windows_environment()
    report["source_at_measurement"] = {
        "head": sp.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "tracked_changes": sp.check_output(["git", "status", "--short", "--untracked-files=no"],
                                            cwd=ROOT, text=True).splitlines()}
    json_file(folder / "summary.json", report)
    print(json.dumps(report, indent=2), flush=True)
    if args.phase == "startup":
        require(all(result["idle_all_samples_passed"] for result in results.values()),
                "not all native windows remained idle; see the saved samples")
    elif args.phase == "input":
        require(all(result["complete"] for result in report["results"].values()),
                "incomplete input observations; see the saved samples")


if __name__ == "__main__":
    main()
