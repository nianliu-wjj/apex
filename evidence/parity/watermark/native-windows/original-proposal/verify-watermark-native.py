"""Read-only verification of prepared references or an existing native capture.

No directory is created, no file is written, and no child process or native/browser
session is started. Without --capture, this verifies only the existing 30 official
browser references and comparator self-tests; it cannot report native success.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import runpy

from PIL import Image


HERE = Path(__file__).resolve().parent
CHECK = runpy.run_path(str(HERE / "check-watermark-windows.py"))
require, sha = CHECK["require"], CHECK["sha"]
ROOT = CHECK["ROOT"]


def compare_artifacts(folder: Path, entries: list, exclusions: set[str]) -> None:
    actual = {path.relative_to(folder).as_posix() for path in folder.rglob("*") if path.is_file()}
    expected = {entry["path"] for entry in entries}
    require(len(expected) == len(entries), "unique exact artifact membership")
    require(actual == expected | exclusions, "exact stored capture membership")
    for entry in entries:
        path = folder / entry["path"]
        require(path.resolve().is_relative_to(folder.resolve()), "artifact remains inside capture directory")
        raw = path.read_bytes()
        require(len(raw) == entry["bytes"] and sha(raw) == entry["sha256"], f"stored artifact bytes: {entry['path']}")


def verify_capture(folder: Path, refs: dict, current_lock: dict) -> dict:
    manifest_path = folder / "manifest.json"
    manifest_raw = manifest_path.read_bytes()
    manifest = json.loads(manifest_raw)
    compare_artifacts(folder, manifest["artifacts"], {"manifest.json"})
    stored_lock = json.loads((folder / "reference-lock.json").read_bytes())
    require(stored_lock == current_lock, "capture reference lock equals all verified frozen browser bytes")
    require(manifest["executable_before"] == manifest["executable_after"]
            and not manifest["executable_changed"], "executed binary stable before/after")
    require(manifest["sources_before"] == manifest["sources_after"]
            and not manifest["source_changed"], "captured source stable before/after")
    require(json.loads((folder / "sources-before.json").read_bytes()) == manifest["sources_before"]
            and json.loads((folder / "sources-after.json").read_bytes()) == manifest["sources_after"],
            "historical source snapshot files equal manifest; later worktree is not substituted")
    cases = manifest["cases"]
    require(len(cases) == 12 and {(row["backend_requested"], row["case"]) for row in cases}
            == {(backend, case) for backend in ("gpu", "software") for case in CHECK["CASES"]},
            "exact two-backend six-case membership")
    computed = []
    for stored in cases:
        backend, case = stored["backend_requested"], stored["case"]
        child = folder / f"{backend}-{case}"
        result = json.loads((child / "result.json").read_bytes())
        require(result == stored, "unaltered per-case result and outer manifest")
        compare_artifacts(child, stored["artifacts"], {"result.json"})
        current = {"case": case, "backend": backend, "capture_valid": False,
                   "full_frame_exact": stored["initial_full_frame_exact"],
                   "tile_browser_rgba_exact": stored["tile_browser_rgba_exact"]}
        # Failed native capture is retained and reported as failed. Do not invent the
        # missing output required for a fully valid capture.
        if not stored["capture_valid"]:
            if "full_frame" in stored:
                with Image.open(refs[("1.5", case)]["frame_path"]) as reference, Image.open(child / "actual.frame.png") as actual:
                    diff = CHECK["difference"](reference.convert("RGB"), actual.convert("RGB"))
                require(diff == stored["full_frame"] and diff["exact"] == current["full_frame_exact"],
                        "failed capture retains the actual recomputed full-frame comparison")
            else:
                require(not current["full_frame_exact"], "missing frame cannot claim exact comparison")
            if "tile" in stored:
                tile = CHECK["native_tile"](child, stored["initial_native_metadata"], refs[("1.5", case)], False)
                if tile["actual_image_present"]:
                    require(tile["periodicity"] == stored["tile"]["periodicity"]
                            and tile["browser_getImageData_rgba"] == stored["tile"]["browser_getImageData_rgba"],
                            "failed capture retains actual exact atlas comparison")
                    tile_pass = tile["periodicity"]["all_atlas_bytes_periodic"] and tile["browser_getImageData_rgba"]["exact"]
                else:
                    require(tile == stored["tile"], "failed capture retains actual absence")
                    tile_pass = tile["expected_absence"] and tile["reference_all_bytes_zero"]
                require(tile_pass == current["tile_browser_rgba_exact"], "failed capture tile claim follows bytes")
            else:
                require(not current["tile_browser_rgba_exact"], "missing tile cannot claim exact comparison")
            current["failure"] = stored["failures"]
            computed.append(current)
            continue
        require(stored["dpi"] == 144 and stored["client_px"] == [480, 288], "actual DPI144 physical extent")
        require(stored["pid"] > 0 and stored["hwnd"] > 0 and stored["visible_owned_window"], "stored exact owned native window provenance")
        require(stored["stable_captures_clicks_0"] == stored["stable_captures_clicks_1"] == 2,
                "two equal captures before and after actual queued activation")
        require(stored["activation"] == {
            "method": "queued native WM_MOUSEMOVE/WM_LBUTTONDOWN/WM_LBUTTONUP to owned HWND",
            "client_px": [240, 144], "physical_mouse_claim": False}, "explicit native-message input evidence boundary")
        rows = CHECK["load_rows"](child / "stdout.txt")
        initial = stored["initial_native_metadata"]
        native_initial = dict(initial)
        native_initial.pop("case")
        require(native_initial in rows and stored["activated_native_metadata"] in rows,
                "actual initial and activated JSON rows are present in raw native stdout")
        CHECK["validate_geometry"](initial, case, stored["dpi"])
        CHECK["validate_geometry"](stored["activated_native_metadata"], case, stored["dpi"])
        require(initial["clicks"] == 0 and stored["activated_native_metadata"]["clicks"] == 1,
                "actual underlying button activation through dedicated watermark leaf")
        closed = [row for row in rows if row.get("kind") == "closed"]
        require(len(closed) == 1 and closed[0] == stored["native_frame_counters"] and stored["exit_code"] == 0,
                "raw unique clean-close frame counter")
        stats = closed[0]
        require(stats["frames"] > 0 and not stats["render_error"] and stats["backend"] == f"--{backend}"
                and stats["gpu_submissions"] == (stats["frames"] if backend == "gpu" else 0),
                "actual native backend frame counter contract")
        ref = refs[("1.5", case)]
        with Image.open(ref["frame_path"]) as reference, Image.open(child / "actual.frame.png") as actual:
            diff = CHECK["difference"](reference.convert("RGB"), actual.convert("RGB"))
        require(diff == stored["full_frame"], "independent full original frame recomputation")
        tile = CHECK["native_tile"](child, initial, ref, False)
        if tile["actual_image_present"]:
            require(tile["periodicity"] == stored["tile"]["periodicity"]
                    and tile["browser_getImageData_rgba"] == stored["tile"]["browser_getImageData_rgba"],
                    "exact all-atlas periodicity and browser RGBA comparison recomputation")
            for key in ("actual_cell_statistics", "browser_cell_statistics", "ink_right_of_nominal_tile_width", "period_logical"):
                require(tile[key] == stored["tile"][key], f"actual tile detail recomputation: {key}")
            tile_pass = tile["periodicity"]["all_atlas_bytes_periodic"] and tile["browser_getImageData_rgba"]["exact"]
        else:
            require(tile == stored["tile"], "no synthetic tile substituted for absent native bitmap")
            tile_pass = tile["expected_absence"] and tile["reference_all_bytes_zero"]
        if case in ("empty", "alpha0"):
            with Image.open(child / "activated.actual.frame.png") as after:
                flat = CHECK["difference"](Image.new("RGB", (480, 288), (235, 245, 255)), after.convert("RGB"))
            require(flat == stored["activated_flat_background"]["comparison"] and flat["exact"],
                    "harness-derived no-image activated background exact recomputation")
        require(diff["exact"] == stored["initial_full_frame_exact"]
                and tile_pass == stored["tile_browser_rgba_exact"], "stored exact comparison booleans follow pixels")
        current.update(capture_valid=True, full_frame_exact=diff["exact"], tile_browser_rgba_exact=tile_pass)
        computed.append(current)
    valid = all(row["capture_valid"] for row in computed)
    full = all(row["full_frame_exact"] for row in computed)
    tile = all(row["tile_browser_rgba_exact"] for row in computed)
    exact = valid and full and tile
    require(manifest["native_cases_valid"] == valid
            and manifest["all_initial_full_frame_exact"] == full
            and manifest["all_tile_browser_rgba_comparisons_or_expected_absences_passed"] == tile
            and manifest["all_comparison_checks_passed"] == exact and manifest["passed"] == exact,
            "final stored claims follow recomputed native evidence")
    return {"capture": str(folder), "manifest_sha256": sha(manifest_raw), "integrity_passed": True,
            "native_cases": len(computed), "native_cases_valid": valid, "full_frame_exact": full,
            "tile_browser_rgba_exact": tile, "comparisons_passed": exact, "cases": computed,
            "boundary": "read-only recomputation of recorded native evidence; no new native run, FPS, other DPI or full-feature claim"}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--capture", type=Path, help="existing capture directory; never generated or updated here")
    parser.add_argument("--manifest-sha256", help="optional externally frozen expected capture manifest bytes")
    args = parser.parse_args()
    report = {"read_only": True, "subprocesses_started": 0, "files_written": 0,
              "self_test": CHECK["self_test"](), "native_runs_in_this_invocation": 0}
    try:
        refs, lock = CHECK["references"]()
        report.update(reference_cases=len(refs), reference_artifacts=len(lock["artifacts"]), reference_integrity_passed=True)
        if args.capture:
            folder = args.capture.resolve()
            if args.manifest_sha256:
                require(sha((folder / "manifest.json").read_bytes()) == args.manifest_sha256,
                        "externally supplied frozen capture manifest identity")
            report["native"] = verify_capture(folder, refs, lock)
            report["passed"] = report["native"]["comparisons_passed"]
        else:
            report.update(passed=True, native_validation_completed=False,
                          boundary="only frozen references and comparator checked; this invocation establishes no native build or run")
    except Exception as error:
        report.update(passed=False, failure=str(error))
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
