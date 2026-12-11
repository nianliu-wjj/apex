"""Collect one whole60 table run per backend. Exit zero means complete diagnostics, not a performance pass."""
import argparse
from contextlib import contextmanager
import ctypes as ct
from ctypes import wintypes as w
import json
import math
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import time
from unittest.mock import patch
from paired_identity import (ROOT, current_source, file_identity, frozen_identity,
                             load_analyzer, load_measure, require)

EXTENT = [1620, 1110]
DPI = 144


def save(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as output:
        json.dump(value, output, indent=2, ensure_ascii=False, allow_nan=False)
        output.write("\n")


def launch_environment(environ, csv_path):
    # A Windows environment is case insensitive. Never reuse an inherited exporter path.
    result = {key: value for key, value in environ.items()
              if key.upper() not in ("APEX_LOG", "APEX_BENCHMARK_FRAMES_CSV")}
    result["APEX_BENCHMARK_FRAMES_CSV"] = str(csv_path.resolve())
    return result


def environment():
    version = sys.getwindowsversion()
    return {"windows": {"major": version.major, "minor": version.minor, "build": version.build,
                        "service_pack": version.service_pack},
            "python": sys.version.split()[0],
            "architecture": os.environ.get("PROCESSOR_ARCHITEW6432", os.environ.get("PROCESSOR_ARCHITECTURE")),
            "processor": os.environ.get("PROCESSOR_IDENTIFIER"), "queries": "Python/sys/environment only; no WMI"}


def completed_fields(log, backend, target_hz, vsync):
    completed = [line for line in log.splitlines() if "Completed 60s native benchmark" in line]
    require(len(completed) == 1, "missing or repeated completed whole60 line")
    fields = dict(re.findall(r"(\w+)=([\w.]+)", completed[0]))
    require(fields.get("backend") == backend.capitalize(), "completed backend differs")
    ready = [line for line in log.splitlines() if "Workbench desktop window ready" in line]
    require(len(ready) == 1 and "Workbench display refresh rate changed" not in log,
            "missing/repeated ready line or refresh changed during the run")
    window = dict(re.findall(r"(\w+)=([\w.]+)", ready[0]))
    require(window.get("vsync") == str(vsync).lower(), "native vsync differs from requested mode")
    require(int(window["effective_hz"]) == target_hz, "native ready Hz differs")
    require([int(window["width"]), int(window["height"])] == EXTENT, "native ready client extent differs")
    require(math.isclose(float(window["scale"]), DPI / 96), "native ready scale differs from DPI144")
    return fields


def paired_analysis(analyzer, csv_path, log, row, backend, target_hz, vsync):
    require("rejected" not in row, f"legacy cadence rejected: {row.get('rejected')}")
    fields = completed_fields(log, backend, target_hz, vsync)
    metadata, frames = analyzer.parse(csv_path.read_text(encoding="utf-8"), target_hz)
    require(metadata.get("scenario") == "Table" and metadata.get("backend") == backend.capitalize(),
            "CSV scenario/backend differs from this process")
    require(math.isclose(float(metadata["seconds"]), float(fields["seconds"]), abs_tol=1e-6),
            "CSV and completed line durations differ")
    require(float(fields["gpu_frames"]) == (len(frames) if backend == "gpu" else 0),
            "CSV frame count and completed GPU counter differ")
    result = analyzer.analyze(metadata, frames)
    # Retain both: legacy cadence P95 uses the recent 4096 profiler samples; CSV is whole60.
    result["legacy_cadence_sample"] = row
    result["completed_fields"] = fields
    result["legacy_p95_scope"] = "recent profiler samples, at most 4096; not replaced by whole60 CSV P95"
    result["whole60_streak_matches_runtime"] = (result["maximum_consecutive_late_intervals"]
                                                == float(fields["max_consecutive_late_intervals"]))
    require(result["whole60_streak_matches_runtime"], "fidelity error: CSV whole60 streak differs from runtime")
    result["physical_display_acceptance"] = None
    return result


def collect_one(measure, analyzer, executable, folder, backend, target_hz, vsync):
    folder.mkdir()
    csv_path = folder / "frames.csv"
    observations, samples, process = [], [], {}
    original_points = measure.Desktop.screen_points
    original_at = measure.Desktop.window_at
    is_window = measure.api("user32", "IsWindow", w.BOOL, w.HWND)
    active_proc, active_sample = [None], [None]

    @contextmanager
    def owned_child(args, actual_folder, name, probe=False):
        measure.require(actual_folder == folder and not probe and not csv_path.exists(), "unexpected or reused child output")
        args = [str(executable), *[str(arg) for arg in args[1:]]]
        process["command"] = args
        process["csv_environment"] = str(csv_path.resolve())
        with (folder / f"{name}.log").open("xb") as err, (folder / f"{name}.stdout.raw").open("xb") as out:
            start = time.perf_counter_ns()
            with sp.Popen(args, cwd=ROOT, env=launch_environment(os.environ, csv_path),
                          stdin=sp.DEVNULL, stdout=out, stderr=err, creationflags=sp.CREATE_NO_WINDOW) as proc:
                process.update(pid=proc.pid, qpc_start_ns=start)
                active_proc[0] = proc
                try:
                    yield proc, start
                finally:
                    process["cleanup_before_poll"] = proc.poll()
                    process["collector_killed"] = process["cleanup_before_poll"] is None
                    if process["collector_killed"]:
                        proc.kill()
                    process["exit_code"] = proc.wait(timeout=5)

    def elapsed_ms():
        return (time.perf_counter_ns() - process["qpc_start_ns"]) / 1e6

    def window_state(window, include_process=False):
        state = {"elapsed_ms": elapsed_ms(), "hwnd": int(window or 0)}
        owner = w.DWORD()
        try:
            state["thread_id"] = int(measure.Desktop.window_pid(window, ct.byref(owner)))
            state["owner_pid"] = owner.value
        except OSError as error:
            state["owner_error"] = str(error)
        for key, function in (("visible", measure.Desktop.visible), ("is_window", is_window)):
            try:
                state[key] = bool(function(window))
            except OSError as error:
                state[f"{key}_error"] = str(error)
        if include_process:
            try:
                state["dpi"] = int(measure.Desktop.dpi(window))
            except OSError as error:
                state["dpi_error"] = str(error)
            state["process_poll"] = active_proc[0].poll()
        return state

    def point_observation(point, source):
        # These are fresh native observations. Diagnostic values never substitute for the old any() call.
        found = original_at(point)
        return {"source": source, "screen_px": [point.x, point.y],
                "found": window_state(found), "owned_hwnd": active_sample[0]["hwnd"]}

    def legacy_at(point):
        # Preserve the original short-circuit comparison and query its HWND afresh.
        attempt = {"source": "legacy_window_from_point", "screen_px": [point.x, point.y],
                   "elapsed_ms": elapsed_ms(), "owned_hwnd": active_sample[0]["hwnd"]}
        active_sample[0]["legacy_points"].append(attempt)
        try:
            found = original_at(point)
        except OSError as error:
            attempt["query_error"] = str(error)
            attempt["owned_state_at_error"] = window_state(active_sample[0]["hwnd"], True)
            raise
        attempt["found"] = window_state(found)
        return found

    def owned_points(window):
        sample = {"elapsed_ms": elapsed_ms(), "hwnd": int(window or 0), "diagnostic_points": [], "legacy_points": []}
        samples.append(sample)  # Keep the exception sample before any validation or native call can fail.
        active_sample[0] = sample
        try:
            points, size = original_points(window)
            sample["client_px"] = size
        except OSError as error:
            sample.update(native_state=window_state(window, True), screen_points_error=str(error), status="native_screen_points_failed")
            raise
        state = window_state(window, True)
        sample["native_state"] = state
        # A vanished/non-visible/zero-client window follows the old OSError closed-window path.
        # If the process stays alive, its existing wait timeout and all completion/exposure gates still reject it.
        if (state.get("is_window") is False or state.get("visible") is False or 0 in size
                or state.get("thread_id") == 0 or state.get("dpi") == 0):
            sample["status"] = "closing_or_not_drawable"
            raise OSError("owned window is closed, non-visible or has zero client/DPI during sampling")
        if any(key not in state for key in ("owner_pid", "dpi", "visible", "is_window")):
            sample["status"] = "native_state_incomplete"
            raise OSError("native window state query failed during sampling")
        if state["owner_pid"] != process["pid"]:
            sample["status"] = "foreign_owner"
            measure.require(False, "sampled HWND belongs to another process")
        if size != EXTENT or state["dpi"] != DPI:
            sample["status"] = "actual_client_or_dpi_changed"
            measure.require(False, "actual client/DPI differs from 1620x1110/DPI144")
        sample["status"] = "validated"
        for point in points:
            try:
                sample["diagnostic_points"].append(point_observation(point, "additional_diagnostic_window_from_point"))
            except OSError as error:
                sample["diagnostic_points_error"] = str(error)
                sample["diagnostic_point_failure"] = {"screen_px": [point.x, point.y],
                    "elapsed_ms": elapsed_ms(), "error": str(error)}
                break  # Retain actual partial points; no invented HWND or placeholder result.
        observations.append({"elapsed_ms": (time.perf_counter_ns() - process["qpc_start_ns"]) / 1e6,
                             "hwnd": int(window), "pid": state["owner_pid"], "client_px": size, "dpi": state["dpi"]})
        return points, size

    with patch.object(measure, "child", owned_child), patch.object(measure.Desktop, "screen_points", owned_points), \
            patch.object(measure.Desktop, "window_at", legacy_at):
        row = measure.cadence_sample(folder, backend, 1, EXTENT, target_hz, vsync, "Table")
    save(folder / "window-observations.json", observations)
    save(folder / "window-samples.json", samples)
    save(folder / "process.json", process)
    result = {"backend": backend, "requested_hz": target_hz, "vsync": vsync,
              "legacy_cadence_sample": row, "collection_complete": False,
              "workbench_internal_pass": row.get("workbench_internal_pass"),
              "legacy_cadence_subset_passed": row.get("cadence_budget_met"),
              "additional_window_point_diagnostics": "8 fresh queries per validated sample; overhead uncalibrated; never used by legacy gates",
              "physical_display_acceptance": None, "overall_acceptance": None}
    try:
        require(len(observations) == row["expose_checks"] and len(observations) >= 100,
                "missing owned HWND/client/DPI observations")
        log = (folder / f"{backend}-1.log").read_text(encoding="utf-8")
        analysis = paired_analysis(analyzer, csv_path, log, row, backend, target_hz, vsync)
        save(folder / "analysis.json", analysis)
        result.update(collection_complete=True, csv_budget_subset=analysis["unchanged_budget_checks_recomputable_from_export"],
                      whole60_streak_matches_runtime=analysis["whole60_streak_matches_runtime"])
    except (ValueError, KeyError, OSError) as error:
        result["collection_error"] = str(error)
    result["artifacts"] = {path.name: file_identity(path) for path in sorted(folder.iterdir()) if path.is_file()}
    save(folder / "result.json", result)
    return result


def parser():
    arguments = argparse.ArgumentParser(description=__doc__)
    arguments.add_argument("--frozen-dir", type=Path, required=True)
    arguments.add_argument("--regression-dir", type=Path, required=True)
    arguments.add_argument("--output", type=Path, required=True)
    arguments.add_argument("--backend", choices=("gpu", "software", "both"), default="both")
    arguments.add_argument("--target-hz", type=int, choices=(120, 144, 165, 180), default=120)
    mode = arguments.add_mutually_exclusive_group(required=True)
    mode.add_argument("--vsync", action="store_true")
    mode.add_argument("--no-vsync", action="store_true")
    return arguments


def main():
    args = parser().parse_args()
    require(sys.platform == "win32", "native paired collector requires Windows")
    output = args.output.resolve()
    require(output.is_relative_to((ROOT / "target").resolve()), "output must remain under workspace target")
    identity, expected = frozen_identity(args.frozen_dir, args.regression_dir)
    executable = Path(identity["executable"])
    output.mkdir(parents=True, exist_ok=False)
    save(output / "frozen-identity.json", identity)
    (output / "source-before.json").write_bytes((args.frozen_dir / "source-before.json").read_bytes())
    save(output / "environment.json", environment())
    save(output / "collector-identity.json", {str(path): file_identity(path) for path in
         [Path(__file__), Path(__file__).with_name("paired_identity.py"), ROOT / "scripts/measure-winc-windows.py",
          ROOT / "scripts/test_measure_winc_windows.py", ROOT / "scripts/analyze-benchmark-frames.py"]})
    measure, analyzer = load_measure(), load_analyzer()
    measure.checked(measure.api("user32", "SetProcessDpiAwarenessContext", w.BOOL, w.HANDLE)(w.HANDLE(-4)))
    results = []
    for backend in (("gpu", "software") if args.backend == "both" else (args.backend,)):
        before = current_source(expected)
        binary_before = file_identity(executable)
        require(binary_before == {key: identity["build"]["binary"][key] for key in ("bytes", "sha256")},
                "executable changed before run")
        result = collect_one(measure, analyzer, executable, output / backend, backend, args.target_hz, args.vsync)
        save(output / backend / "source-before.json", before)
        result["binary_before"] = binary_before
        try:
            actual = current_source(expected, require_match=False)
            save(output / backend / "source-after.json", actual)
            result["binary_after"] = file_identity(executable)
            require(actual == expected, "source changed during run")
            require(result["binary_after"] == binary_before, "executable changed during run")
            result["source_binary_unchanged"] = True
        except (ValueError, OSError) as error:
            result.update(collection_complete=False, source_binary_unchanged=False, identity_error=str(error))
        results.append(result)
        save(output / backend / "final-result.json", result)
    summary = {"scope": "one whole60 native Table submission diagnostic per selected backend; no overall or physical pass",
               "requested_hz": args.target_hz, "vsync": args.vsync, "results": results,
               "collection_complete": all(row["collection_complete"] for row in results),
               "workbench_all_internal_passed": all(row.get("workbench_internal_pass") is True for row in results),
               "physical_display_acceptance": None, "overall_acceptance": None}
    save(output / "summary.json", summary)
    save(output / "artifacts.json", {str(path.relative_to(output)): file_identity(path)
         for path in sorted(output.rglob("*")) if path.is_file()})
    print(json.dumps(summary, indent=2))
    return 0 if summary["collection_complete"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
