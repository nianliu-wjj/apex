"""Read-only Watermark archive/source/storage audit with every recorded native case.

Default exit zero means evidence integrity only. --require-comparison retains the
original exact all-case gate; both recorded native rounds fail that gate.
"""

import argparse
import ast
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess

from PIL import Image

PREFIX = "evidence/parity/watermark/native-windows"
MANIFEST_SHA = "349377f7d07f113fb85da03f22446f228df1c76b2d2f01a4a49aa2d27d52860f"
CASES = ("default", "rotated", "fractional", "gap-ink", "empty", "alpha0")
SOURCE_PATH = "crates/apex-runtime/examples/watermark.rs"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def safe(name):
    require(name and not name.startswith("/") and "\\" not in name and ":" not in name
            and all(part not in ("", ".", "..") for part in name.split("/")), "unsafe path")
    return name


class Reader:
    def __init__(self, root, storage="worktree"):
        self.root, self.storage = root.resolve(), storage

    def git(self, *args):
        run = subprocess.run(["git", "-c", "core.fsmonitor=false", "-C", str(self.root), *args], capture_output=True, check=False)
        require(run.returncode == 0, "Git read failed: " + run.stderr.decode("utf-8", "replace"))
        return run.stdout

    def project(self, name):
        name = safe(name)
        if self.storage == "index":
            return self.git("show", ":" + name)
        if self.storage == "head":
            return self.git("show", "HEAD:" + name)
        path = self.root / name
        require(not path.is_symlink() and path.resolve().is_relative_to(self.root), "source escaped root")
        return path.read_bytes()

    def read(self, name):
        return self.project(PREFIX + "/" + safe(name))

    def paths(self):
        if self.storage == "worktree":
            base = self.root / PREFIX
            result = set()
            for path in base.rglob("*"):
                require(not path.is_symlink() and path.resolve().is_relative_to(base.resolve()), "artifact symlink/escape")
                if path.is_file():
                    result.add(path.relative_to(base).as_posix())
            return result
        args = ("ls-files", "--stage", "-z", "--", PREFIX) if self.storage == "index" else ("ls-tree", "-r", "-z", "HEAD", "--", PREFIX)
        result = set()
        for row in self.git(*args).split(b"\0"):
            if not row:
                continue
            meta, name = row.split(b"\t", 1)
            fields = meta.split()
            require(len(fields) == 3 and fields[0] == b"100644"
                    and (fields[2] == b"0" if self.storage == "index" else fields[1] == b"blob"), "unmerged/nonregular artifact")
            name = name.decode("utf-8")
            require(name.startswith(PREFIX + "/"), "artifact escaped scope")
            relative = safe(name[len(PREFIX) + 1:])
            require(relative not in result, "duplicate artifact")
            result.add(relative)
        return result


def pure_comparators(raw):
    """Execute only four fixed pure functions from the locked original owned helper."""
    tree = ast.parse(raw.decode("utf-8"))
    names = {"difference", "periodic_cell", "rgba_statistics", "validate_geometry"}
    nodes = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name in names]
    require({node.name for node in nodes} == names and len(nodes) == 4, "exact pure comparator extraction")
    namespace = {"Image": Image, "require": require, "sha": lambda data: sha256(data).hexdigest()}
    exec(compile(ast.Module(body=nodes, type_ignores=[]), "locked-original-pure-comparators", "exec"), namespace)
    return namespace


def image(raw, mode):
    with Image.open(BytesIO(raw)) as opened:
        return opened.convert(mode)


def aggregate(cases):
    valid = all(row["capture_valid"] for row in cases)
    full = all(row["full_frame_exact"] for row in cases)
    tile = all(row["tile_browser_rgba_exact"] for row in cases)
    return {"case_count": len(cases), "valid_capture_count": sum(row["capture_valid"] for row in cases),
            "native_cases_valid": valid, "all_initial_full_frame_exact": full,
            "all_tile_browser_rgba_comparisons_or_expected_absences_passed": tile,
            "all_comparison_checks_passed": valid and full and tile, "passed": valid and full and tile}


def case_record(reader, round_name, stored, pure, ref, available):
    case, backend = stored["case"], stored["backend_requested"]
    prefix = f"native/{round_name}/{backend}-{case}/"
    require(json.loads(reader.read(prefix + "result.json")) == stored, "case result equals raw manifest")
    rows = []
    ignored = 0
    for line in reader.read(prefix + "stdout.txt").splitlines():
        try:
            rows.append(json.loads(line))
        except (ValueError, UnicodeDecodeError):
            ignored += 1
    frames = [row for row in rows if row.get("kind") == "closed"]
    require(len(frames) == 1 and frames[0] == stored["native_frame_counters"], "raw unique close counters")
    require(stored["exit_code"] == 0 and frames[0]["frames"] > 0 and frames[0]["backend"] == "--" + backend
            and frames[0]["gpu_submissions"] == (frames[0]["frames"] if backend == "gpu" else 0)
            and not frames[0]["render_error"], "actual backend/exit counters")
    current = {"case": case, "backend_requested": backend, "capture_valid": stored["capture_valid"],
               "full_frame_exact": False, "tile_browser_rgba_exact": False,
               "clicks_0_to_1_verified": False, "failures": stored["failures"],
               "occlusion_rejections": stored["occlusion_rejections"],
               "last_occlusion": stored.get("last_occlusion"), "stdout_ignored_nonjson_lines": ignored}
    initial = stored.get("initial_native_metadata")
    if initial is not None:
        raw_initial = dict(initial)
        raw_initial.pop("case")
        require(raw_initial in rows, "initial metadata exists in actual stdout")
    else:
        initial = next((dict(row, case=case) for row in rows if row.get("kind") == "presented-view" and row.get("clicks") == 0), None)
    if stored["capture_valid"]:
        activated = stored["activated_native_metadata"]
        require(activated in rows, "activated metadata exists in raw stdout")
        require(stored["dpi"] == 144 and stored["client_px"] == [480, 288]
                and stored["visible_owned_window"] and stored["pid"] > 0 and stored["hwnd"] > 0,
                "actual recorded native DPI/physical bounds/owned HWND")
        pure["validate_geometry"](initial, case, stored["dpi"])
        pure["validate_geometry"](activated, case, stored["dpi"])
        require(initial["clicks"] == 0 and activated["clicks"] == 1
                and stored["stable_captures_clicks_0"] == stored["stable_captures_clicks_1"] == 2,
                "actual two stable captures and queued click 0 to 1")
        require(stored["activation"] == {"method": "queued native WM_MOUSEMOVE/WM_LBUTTONDOWN/WM_LBUTTONUP to owned HWND",
                "client_px": [240, 144], "physical_mouse_claim": False}, "unmodified native input method")
        current["clicks_0_to_1_verified"] = True
    if prefix + "actual.frame.png" in available:
        diff = pure["difference"](image(ref["frame"], "RGB"), image(reader.read(prefix + "actual.frame.png"), "RGB"))
        if "full_frame" in stored:
            require(diff == stored["full_frame"], "original exact whole-frame pixel comparison")
            current["full_frame_exact"] = diff["exact"]
        current["available_frame_comparison"] = diff
    else:
        require(not stored["initial_full_frame_exact"], "missing captured frame cannot claim exact")
    if initial is not None:
        atlas = initial["atlas"]
        if atlas is None:
            require(not initial["commands"], "absent native atlas has no synthetic commands")
            tile = {"actual_image_present": False, "compared": False, "reference_all_bytes_zero": not any(ref["rgba"]),
                    "expected_absence": case in ("empty", "alpha0"),
                    "boundary": "no synthetic native transparent tile is created or compared"}
            if "tile" in stored:
                require(tile == stored["tile"], "actual no-image absence follows original reference bytes")
                current["tile_browser_rgba_exact"] = tile["reference_all_bytes_zero"] and tile["expected_absence"]
            current["available_tile_comparison"] = tile
        else:
            require(atlas["format"] == "Rgba8Srgb" and atlas["same_native_allocation"], "unmodified actual native atlas")
            raw = reader.read(prefix + "atlas/" + safe(atlas["file"]))
            require(len(raw) == atlas["bytes"], "actual exported atlas dense byte length")
            cell, period = pure["periodic_cell"](raw, tuple(atlas["pixels"]), ref["cell"])
            actual = Image.frombytes("RGBA", ref["cell"], cell)
            expected = Image.frombytes("RGBA", ref["cell"], ref["rgba"])
            decoded = image(ref["png"], "RGBA")
            comparisons = {"periodicity": period, "browser_getImageData_rgba": pure["difference"](expected, actual),
                          "pillow_decoded_original_png_rgba": pure["difference"](decoded, actual),
                          "browser_getImageData_vs_pillow_png": pure["difference"](expected, decoded)}
            if "tile" in stored:
                for key, value in comparisons.items():
                    require(value == stored["tile"][key], "original exact tile pixel detail: " + key)
                require(pure["rgba_statistics"](cell) == stored["tile"]["actual_cell_statistics"]
                        and pure["rgba_statistics"](ref["rgba"]) == stored["tile"]["browser_cell_statistics"], "actual alpha/RGB histograms")
                require(reader.read(prefix + "actual-cell.rgba") == cell
                        and image(reader.read(prefix + "actual-cell.png"), "RGBA").tobytes() == cell,
                        "stored raw/PNG crop equals every-byte checked atlas crop")
                current["tile_browser_rgba_exact"] = period["all_atlas_bytes_periodic"] and comparisons["browser_getImageData_rgba"]["exact"]
            # For a rejected capture, this is diagnostic only; missing original comparisons stay failed.
            current["available_tile_comparison"] = comparisons
    if stored["capture_valid"] and case in ("empty", "alpha0"):
        flat = pure["difference"](Image.new("RGB", (480, 288), (235, 245, 255)), image(reader.read(prefix + "activated.actual.frame.png"), "RGB"))
        require(flat == stored["activated_flat_background"]["comparison"] and flat["exact"], "original harness-derived activated no-image background")
        current["activated_background_exact"] = flat["exact"]
    require(current["full_frame_exact"] == stored["initial_full_frame_exact"]
            and current["tile_browser_rgba_exact"] == stored["tile_browser_rgba_exact"], "stored strict booleans follow actual available comparisons")
    current["all_comparison_checks_passed"] = current["capture_valid"] and current["full_frame_exact"] and current["tile_browser_rgba_exact"]
    require(current["all_comparison_checks_passed"] == stored["all_comparison_checks_passed"], "per-case original strict gate")
    return current


def tests_from_raw(raw):
    rows = re.findall(r"(?m)^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;", raw.decode("utf-8"))
    return {"programs": len(rows), "passed": sum(int(row[1]) for row in rows),
            "failed": sum(int(row[2]) for row in rows), "ignored": sum(int(row[3]) for row in rows)}


def derive(reader, check_source=False):
    load = lambda name: json.loads(reader.read(name))
    available = reader.paths()
    manifest_raw = reader.read("manifest.json")
    require(sha256(manifest_raw).hexdigest() == MANIFEST_SHA, "fixed archive manifest SHA")
    manifest = json.loads(manifest_raw)
    members = {row["path"] for row in manifest["artifacts"]}
    require(len(members) == len(manifest["artifacts"]) == manifest["artifact_count"] and available == members | {"manifest.json"}, "exact archive membership")
    for row in manifest["artifacts"]:
        data = reader.read(row["path"])
        require(len(data) == row["bytes"] and sha256(data).hexdigest() == row["sha256"], "artifact identity: " + row["path"])
    origin = load("original-proposal/candidate-manifest.json")
    require(origin["artifact_count"] == len(origin["artifacts"]) == 11
            and {row["path"] for row in origin["artifacts"]} | {"candidate-manifest.json"}
            == {path[len("original-proposal/"):] for path in available if path.startswith("original-proposal/")}, "original candidate11 immutable membership")
    for row in origin["artifacts"]:
        data = reader.read("original-proposal/" + row["path"])
        require(len(data) == row["bytes"] and sha256(data).hexdigest() == row["sha256"], "original candidate bytes")
    pure = pure_comparators(reader.read("original-proposal/check-watermark-windows.py"))
    source = load("frozen/source.json")
    binary = load("frozen/binary.json")
    require(len(source) == binary["source_file_count"] == 677 and sha256(reader.read("frozen/source.json")).hexdigest() == binary["source_snapshot_sha256"], "historical frozen677 source identity")
    owned = load("owned-identity.json")
    require(sha256(reader.read("owned-source.rs")).hexdigest() == source[SOURCE_PATH] == owned["sha256"]
            and reader.read("owned-source.rs").replace(b"\r\n", b"\n") == reader.read("owned-lf.rs"), "final owned raw/LF source identity")
    require(sha256(reader.read("failed-owned-source.rs")).hexdigest() == load("checks/checks-001/source-before.json")[SOURCE_PATH], "reconstructed actual first failed source bytes")
    if check_source:
        require(reader.project(SOURCE_PATH).replace(b"\r\n", b"\n") == reader.read("owned-lf.rs"), "current owned production canonicalLF")
    rounds = []
    for number in ("001", "002"):
        prefix = "checks/checks-" + number + "/"
        require(reader.read(prefix + "source-before.json") == reader.read(prefix + "source-after.json"), "stable historical checks round " + number)
        require(len(load(prefix + "source-after.json")) == 677, "historical count677")
        rows = load(prefix + "checks.json")
        for row in rows:
            require(row["source_unchanged"] and sha256(reader.read(prefix + row["name"] + ".txt")).hexdigest() == row["raw_sha256"], "raw command log identity")
        if number == "001":
            require(len(rows) == 1 and rows[0]["exit_code"] == 101 and b"error[E0616]" in reader.read(prefix + "runtime-tests.txt"), "original compiler private-style failure retained")
        else:
            require(len(rows) == 4 and all(row["exit_code"] == 0 for row in rows)
                    and reader.read(prefix + "source-after.json") == reader.read("frozen/source.json"), "final checks/build source exactly frozen")
            require(rows[2]["command"] == binary["build_command"] and rows[2]["raw_sha256"] == binary["build_log_sha256"], "real frozen binary build provenance")
        rounds.append({"round": number, "exit_codes": [row["exit_code"] for row in rows], "tests": tests_from_raw(reader.read(prefix + "runtime-tests.txt"))})
    browser = load("reference/manifest.json")
    lock = load("original-proposal/reference-lock.json")
    require(sha256(reader.read("reference/manifest.json")).hexdigest() == lock["manifest"]["sha256"], "original official browser reference manifest")
    browser_members = {row["path"]: row for row in browser["artifacts"]}
    for row in lock["artifacts"]:
        require(browser_members[row["path"]] == row, "official selected reference metadata")
        data = reader.read("reference/" + row["path"])
        require(len(data) == row["bytes"] and sha256(data).hexdigest() == row["sha256"], "official selected reference pixels/raw")
    refs = {}
    for case in CASES:
        prefix = "reference/raw-output/dpi-1.5/" + case
        record = load(prefix + ".json")
        refs[case] = {"cell": (record["tile"]["width"], record["tile"]["height"]),
                      "rgba": reader.read(prefix + ".tile.rgba"), "png": reader.read(prefix + ".tile.png"),
                      "frame": reader.read(prefix + ".frame.png")}
    native = []
    for number in ("001", "002"):
        outer = load("native/native-" + number + "/manifest.json")
        native_prefix = "native/native-" + number + "/"
        require({row["path"] for row in outer["artifacts"]} | {"manifest.json"}
                == {path[len(native_prefix):] for path in available if path.startswith(native_prefix)},
                "exact original native artifact membership")
        for row in outer["artifacts"]:
            data = reader.read(native_prefix + row["path"])
            require(len(data) == row["bytes"] and sha256(data).hexdigest() == row["sha256"], "original native byte identity")
        require(len(outer["cases"]) == 12 and {(row["backend_requested"], row["case"]) for row in outer["cases"]}
                == {(backend, case) for backend in ("gpu", "software") for case in CASES}, "all12 cases retained")
        require(outer["executable_before"] == outer["executable_after"] and not outer["executable_changed"]
                and outer["executable_before"]["sha256"] == binary["sha256"], "native frozen EXE stable")
        require(outer["sources_before"] == outer["sources_after"] and not outer["source_changed"], "native historical source stable")
        require(load(native_prefix + "sources-before.json") == outer["sources_before"]
                and load(native_prefix + "sources-after.json") == outer["sources_after"], "native raw selected source JSON")
        for row in outer["sources_before"]:
            if row["path"] in source:
                require(row["sha256"] == source[row["path"]], "native selected sources belong frozen677")
            elif row["path"] == "scripts/check-native-view-windows.py":
                require(row["sha256"] == sha256(reader.read("helpers/check-native-view-windows.py")).hexdigest(), "native original HWND helper")
            elif row["path"] == "target/reference/watermark-apex-native-proposed/check-watermark-windows.py":
                require(row["sha256"] == sha256(reader.read("original-proposal/check-watermark-windows.py")).hexdigest(), "native original collector")
            else:
                raise ValueError("unaccounted selected source outside677: " + row["path"])
        computed = [case_record(reader, "native-" + number, stored, pure, refs[stored["case"]], available) for stored in outer["cases"]]
        summary = aggregate(computed)
        for key in ("native_cases_valid", "all_initial_full_frame_exact", "all_tile_browser_rgba_comparisons_or_expected_absences_passed", "all_comparison_checks_passed", "passed"):
            require(summary[key] == outer[key], "original whole12 strict gate unchanged: " + key)
        native.append({"round": number, **summary, "cases": computed})
    outer_run = load("raw/collection-002/result.json")
    require(outer_run["exit_code"] == 1 and outer_run["source_unchanged"] and outer_run["executable_unchanged"], "actual collector002 exit1 retained")
    for stream in ("stdout", "stderr"):
        require(sha256(reader.read("raw/collection-002/" + stream + ".raw")).hexdigest() == outer_run[stream + "_sha256"], "exact outer collector stream")
    outer_lines = re.findall(r"(?m)^(gpu|software) ([a-z0-9-]+): capture=(True|False) frame=(True|False) tile=(True|False) DPI=(\d+)\r?$",
                            reader.read("raw/collection-002/stdout.raw").decode("utf-8"))
    require(len(outer_lines) == 12, "actual all12 outer collector lines")
    raw_cases = {(row["backend_requested"], row["case"]): row for row in native[1]["cases"]}
    for backend, case, valid, full, tile, dpi in outer_lines:
        row = raw_cases[(backend, case)]
        require((valid == "True", full == "True", tile == "True", int(dpi))
                == (row["capture_valid"], row["full_frame_exact"], row["tile_browser_rgba_exact"], 144), "outer actual line equals pixels/raw")
    verifier = load("raw/verification-002/result.json")
    require(verifier["exit_code"] == 1
            and verifier["script_sha256"] == sha256(reader.read("original-proposal/verify-watermark-native.py")).hexdigest()
            and verifier["manifest_sha256"] == sha256(reader.read("native/native-002/manifest.json")).hexdigest(), "actual original verifier002 exit1/script/capture")
    for stream in ("stdout", "stderr"):
        require(sha256(reader.read("raw/verification-002/" + stream + ".raw")).hexdigest() == verifier[stream + "_sha256"], "original verifier raw stream")
    original_report = json.loads(reader.read("raw/verification-002/stdout.raw"))
    require(not original_report["passed"] and original_report["native"]["integrity_passed"]
            and original_report["native"]["native_cases_valid"] and len(original_report["native"]["cases"]) == 12,
            "original verifier preserved full traversal and exact failed comparisons")
    recorded = load("verification.json")
    require(recorded["native001_valid_captures"] == native[0]["valid_capture_count"]
            and recorded["native002_valid_captures"] == native[1]["valid_capture_count"]
            and recorded["native001_valid_clicks0_to1"] == sum(row["clicks_0_to_1_verified"] for row in native[0]["cases"])
            and recorded["native002_valid_clicks0_to1"] == sum(row["clicks_0_to_1_verified"] for row in native[1]["cases"])
            and recorded["native001_original_strict_passed"] == native[0]["passed"]
            and recorded["native002_original_strict_passed"] == native[1]["passed"], "recorded ledger independently derived")
    return {"evidence_integrity_passed": True, "artifact_count": len(members), "historical_source_count": len(source),
            "checks": rounds, "native": native, "native_comparison_passed": all(row["passed"] for row in native),
            "collector002_actual_exit_code": outer_run["exit_code"], "collector001_outer_stream_saved": False,
            "official_selected_reference_artifacts": len(lock["artifacts"]), "full_browser_cache_reverified": False,
            "current_owned_source_checked": check_source, "performance_acceptance": False,
            "physical_scanout_verified": False, "full_watermark_verified": False, "whole_goal_verified": False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--storage", choices=("worktree", "index", "head"), default="worktree")
    parser.add_argument("--check-source", action="store_true")
    parser.add_argument("--require-comparison", action="store_true")
    args = parser.parse_args()
    result = derive(Reader(args.root, args.storage), args.check_source)
    result.update(files_written=0, cargo_executed=False, native_executed=False, storage=args.storage)
    print(json.dumps(result, ensure_ascii=True, indent=2))
    return 1 if args.require_comparison and not result["native_comparison_passed"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
