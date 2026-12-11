"""Read-only verification. Does not write files, build, run probes, or recollect evidence."""
from __future__ import annotations

import argparse
import difflib
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PREFIX = HERE.relative_to(ROOT).as_posix()


def digest(data: bytes) -> str:
    return sha256(data).hexdigest()


def lf(data: bytes) -> bytes:
    return data.replace(b"\r\n", b"\n")


def git(*args: str) -> bytes:
    result = subprocess.run(["git", *args], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        raise ValueError(f"git read failed ({result.returncode}): {result.stderr.decode(errors='replace').strip()}")
    return result.stdout


def safe(path: str) -> str:
    parsed = PurePosixPath(path)
    if parsed.is_absolute() or ".." in parsed.parts or "\\" in path:
        raise ValueError(f"Unsafe manifest path: {path}")
    return path


def read(path: str, storage: str) -> bytes:
    safe(path)
    if storage == "worktree":
        return (ROOT / path).read_bytes()
    return git("show", (":" if storage == "index" else "HEAD:") + path)


def inventory(storage: str) -> set[str]:
    if storage == "worktree":
        return {item.relative_to(HERE).as_posix() for item in HERE.rglob("*")
                if item.is_file() and "__pycache__" not in item.parts}
    if storage == "index":
        rows = git("ls-files", "--cached", "-z", "--", PREFIX).split(b"\0")
    else:
        rows = git("ls-tree", "-r", "--name-only", "-z", "HEAD", "--", PREFIX).split(b"\0")
    return {row.decode()[len(PREFIX) + 1:] for row in rows if row}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--storage", choices=("worktree", "index", "head"), default="worktree",
                        help="where to read the archive, including manifest and raw artifacts")
    parser.add_argument("--source", choices=("worktree", "index", "head"), default="worktree",
                        help="where to read the ten production paths; compares normalized LF bytes")
    args = parser.parse_args()
    checks: list[tuple[str, bool]] = []

    def check(name: str, passed: bool) -> None:
        checks.append((name, bool(passed)))

    def archive(path: str) -> bytes:
        return read(PREFIX + "/" + safe(path), args.storage)

    try:
        raw_manifest = archive("manifest.json")
        expected_manifest = archive("manifest.sha256").decode().strip().split()
        check("manifest bytes match manifest.sha256", expected_manifest == [digest(raw_manifest), "manifest.json"])
        manifest = json.loads(raw_manifest)
        artifacts = manifest["artifacts"]
        check("artifact count metadata", manifest["artifact_count"] == len(artifacts))
        check("artifact bytes metadata", manifest["artifact_bytes"] == sum(row["bytes"] for row in artifacts))
        expected_inventory = {safe(row["path"]) for row in artifacts} | {"manifest.json", "manifest.sha256"}
        check("exact artifact inventory", expected_inventory == inventory(args.storage))
        check("unique artifact paths", len(expected_inventory) == len(artifacts) + 2)
        check("no EXE artifacts", not any(path.lower().endswith(".exe") for path in expected_inventory))
        for row in artifacts:
            raw = archive(row["path"])
            check("artifact bytes/hash: " + row["path"], len(raw) == row["bytes"] and digest(raw) == row["sha256"])

        source = json.loads(archive("source-manifest.json"))
        check("ten production paths", len(source["files"]) == 10)
        production = []
        for row in source["files"]:
            raw = read(row["path"], args.source)
            raw_saved = archive("source/raw/" + row["path"])
            lf_saved = archive("source/lf/" + row["path"])
            check("raw source identity: " + row["path"], len(raw_saved) == row["raw_bytes"] and digest(raw_saved) == row["raw_sha256"])
            check("normalized source copy: " + row["path"], lf(raw_saved) == lf_saved)
            matched = len(lf(raw)) == row["lf_bytes"] and digest(lf(raw)) == row["lf_sha256"]
            check("production LF identity: " + row["path"], matched)
            production.append({"path": row["path"], "lf_matches": matched,
                               "raw_matches_original_windows_snapshot": digest(raw) == row["raw_sha256"]})

        def expected_patch(base: str, absent: set[str]) -> bytes:
            chunks = []
            for row in source["files"]:
                path = row["path"]
                old = b"" if path in absent else lf(archive(base + "/" + path))
                new = archive("source/lf/" + path)
                if old == new:
                    continue
                chunks.append(f"diff --git a/{path} b/{path}\n")
                if path in absent:
                    chunks.append("new file mode 100644\n")
                chunks.extend(difflib.unified_diff(old.decode().splitlines(keepends=True),
                    new.decode().splitlines(keepends=True), fromfile="/dev/null" if path in absent else "a/" + path,
                    tofile="b/" + path))
            return "".join(chunks).encode()

        initial = json.loads(archive("initial-proposal/proposal.json"))
        absent = {row["path"] for row in initial["candidate_files"] if row["base_sha256"] is None}
        check("final patch maps initial baseline to final LF source", archive("final.patch") == expected_patch("initial-proposal/patch-base", absent))
        check("initial-to-final patch maps actual candidate", archive("initial-to-final.patch") == expected_patch("initial-proposal/candidate", set()))
        check("original proposal patch identity retained", digest(archive("initial-proposal/changes.patch")) == initial["patch_sha256"])
        patch_checks = json.loads(archive("patch-validation/checks.json"))
        check("two read-only reverse patch checks exit zero", len(patch_checks) == 2 and all(row["exit_code"] == 0 and "--check" in row["command"] and "--reverse" in row["command"] for row in patch_checks))
        for row in patch_checks:
            for stream in ("stdout", "stderr"):
                check("reverse patch check raw " + row["name"] + " " + stream, digest(archive("patch-validation/" + row["name"] + "." + stream + ".txt")) == row[stream + "_sha256"])

        frozen_source = json.loads(archive("frozen/source.json"))
        frozen = json.loads(archive("frozen/binary.json"))
        check("frozen source metadata identity", digest(archive("frozen/source.json")) == frozen["source_snapshot_sha256"])
        check("672 frozen source paths", len(frozen_source) == 672 == frozen["source_file_count"])
        for number in range(1, 6):
            folder = f"raw/round-{number:03d}/"
            before = json.loads(archive(folder + "source-before.json"))
            after = json.loads(archive(folder + "source-after.json"))
            rows = json.loads(archive(folder + "checks.json"))
            check(f"round {number} stable source", before == after and len(before) == 672)
            for row in rows:
                check(f"round {number} recorded raw: " + row["name"], digest(archive(folder + row["name"] + ".txt")) == row["raw_sha256"] and row["source_unchanged"])
            check(f"round {number} expected exits", [row["exit_code"] for row in rows] == ([0, 101] if number < 5 else [0, 0, 0, 0]))
            if number == 5:
                check("final tested source equals frozen source", after == frozen_source)
                for row in source["files"]:
                    check("final ten linked to tested snapshot: " + row["path"], after[row["path"]] == row["raw_sha256"])

        totals = {name: {"programs": 0, "passed": 0, "failed": 0, "ignored": 0,
                         "measured": 0, "filtered_out": 0} for name in ("apex-platform", "apex-runtime")}
        crate = "apex-platform"
        for line in archive("raw/round-005/platform-runtime-tests.txt").decode().splitlines():
            if "Running " in line and "apex_runtime-" in line:
                crate = "apex-runtime"
            match = re.search(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out", line)
            if match:
                totals[crate]["programs"] += 1
                for key, value in zip(("passed", "failed", "ignored", "measured", "filtered_out"), map(int, match.groups())):
                    totals[crate][key] += value
        summary = json.loads(archive("test-summary.json"))
        check("test summary computed from raw log", summary["crate_totals"] == totals)
        check("platform 27 passed / 2 ignored / 6 programs", (totals["apex-platform"]["passed"], totals["apex-platform"]["ignored"], totals["apex-platform"]["programs"]) == (27, 2, 6))
        check("runtime 197 passed / 0 ignored / 57 programs", (totals["apex-runtime"]["passed"], totals["apex-runtime"]["ignored"], totals["apex-runtime"]["programs"]) == (197, 0, 57))

        native = json.loads(archive("native/summary.json"))
        check("eight independent native processes", len(native["records"]) == 8)
        check("native success aggregate", native["passed"] and not native["performance_acceptance"] and not native["physical_scanout_verified"] and not native["pixel_reference_verified"])
        presentations = 0
        for row in native["records"]:
            name = row["backend_requested"] + "-" + row["mode"]
            individual = json.loads(archive("native/" + name + "/result.json"))
            check(name + " matches aggregate", individual == row)
            check(name + " success/no timeout", row["exit_code"] == 0 and row["passed"] and not row["timed_out"])
            windows = row["visible_owned_windows"]
            check(name + " two visible HWNDs, one PID", len({item["hwnd"] for item in windows}) == 2 and len({item["pid"] for item in windows}) == 1 and all(item["samples"] > 0 and item["dpi"] > 0 and all(size > 0 for size in item["client"]) for item in windows))
            executable = "multi_view" if row["mode"] == "lifecycle" else "multi_view_failure"
            check(name + " frozen binary metadata", row["binary_sha256"] == frozen["binaries"][executable]["sha256"])
            lines = archive("native/" + name + "/stdout.txt").decode().splitlines()
            prefix = "PASS actual-two-windows" if row["mode"] == "lifecycle" else "PASS actual-dynamic-window"
            check(name + " native PASS", any(line.startswith(prefix) for line in lines))
            count = sum(line.startswith("present window=") for line in lines)
            presentations += count
            if row["mode"] == "lifecycle":
                check(name + " six logged presentations", count == 6)
                check(name + " repeated same label retained", any('window=1 label="window 1 stage 1"' in line and "frames=3 " in line for line in lines))
        check("twelve logged presentations, not FPS", presentations == 12)
        check("performance/physical/pixels not asserted", all(json.loads(archive("native-summary.json"))[key] is False for key in ("performance_acceptance", "physical_scanout_verified", "pixel_reference_verified", "idle_draw_branch_proved_by_lifecycle", "zero_duplicate_presentations_proved")))

        app_prefix = "app-current/"
        app_source = json.loads(archive(app_prefix + "frozen/source.json"))
        app_binary = json.loads(archive(app_prefix + "frozen/binary.json"))
        app_before = json.loads(archive(app_prefix + "round-004/source-before.json"))
        app_after = json.loads(archive(app_prefix + "round-004/source-after.json"))
        check("app 672 source paths stable and equal multi-view freeze", len(app_source) == 672 and app_source == app_before == app_after == frozen_source)
        check("app source JSON bytes equal multi-view freeze", archive(app_prefix + "frozen/source.json") == archive("frozen/source.json"))
        check("app freeze source SHA identity", digest(archive(app_prefix + "frozen/source.json")) == app_binary["source_snapshot_sha256"])
        check("app new frozen EXE metadata", app_binary["sha256"] == "41f853a459d08db62de2ba24650087232aab1433648a361da8bae3fec1e0d950" and app_binary["bytes"] == 18062336 and app_binary["build_exit_code"] == 0 and app_binary["release_size_acceptance"] is False)
        app_checks = json.loads(archive(app_prefix + "round-004/checks.json"))
        check("app four final commands exit zero", len(app_checks) == 4 and all(row["exit_code"] == 0 and row["source_unchanged"] for row in app_checks))
        for row in app_checks:
            check("app recorded raw: " + row["name"], digest(archive(app_prefix + "round-004/" + row["name"] + ".txt")) == row["raw_sha256"])
        app_tests = [tuple(map(int, match.groups())) for match in re.finditer(
            r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out",
            archive(app_prefix + "round-004/app-tests.txt").decode())]
        app_summary = json.loads(archive(app_prefix + "summary.json"))
        check("app 103 passed / 1 ignored / 41 programs", (sum(row[0] for row in app_tests), sum(row[1] for row in app_tests), sum(row[2] for row in app_tests), len(app_tests)) == (103, 0, 1, 41))
        check("app test summary matches raw", all(app_summary[key] == sum(row[index] for row in app_tests) for index, key in enumerate(("passed", "failed", "ignored", "measured", "filtered_out"))) and app_summary["test_programs"] == len(app_tests))
        app_owned = json.loads(archive(app_prefix + "source-manifest.json"))["files"]
        check("app six source paths", len(app_owned) == 6)
        for row in app_owned:
            original = archive(app_prefix + "source/raw/" + row["path"])
            check("app raw source tied to tested snapshot: " + row["path"], digest(original) == row["raw_sha256"] == app_source[row["path"]])
            check("app current production LF: " + row["path"], digest(lf(read(row["path"], args.source))) == row["lf_sha256"] and archive(app_prefix + "source/lf/" + row["path"]) == lf(original))
        app_native = json.loads(archive(app_prefix + "native-003/summary.json"))
        check("app four native records pass", len(app_native["records"]) == 4 and app_native["passed"] and app_native["binary_sha256"] == app_binary["sha256"])
        app_samples = []
        for row in app_native["records"]:
            name = row["backend_requested"] + ("-register-race" if row["register_race"] else "-normal")
            check("app native individual: " + name, json.loads(archive(app_prefix + "native-003/" + name + "/result.json")) == row)
            check("app native exit/identity: " + name, row["passed"] and row["exit_code"] == 0 and not row["timed_out"] and row["binary_sha256"] == app_binary["sha256"])
            samples = row["visible_owned_window_samples"]
            app_samples.append(len(samples))
            check("app visible HWND/PID: " + name, bool(samples) and len({item["pid"] for item in samples}) == 1 and len({item["hwnd"] for item in samples}) == 1 and all(item["visible"] for item in samples))
            prefix = "PASS tracked-message worker-locale worker-replacement register-race=" + str(row["register_race"]).lower()
            check("app native stdout PASS: " + name, any(line.startswith(prefix) for line in archive(app_prefix + "native-003/" + name + "/stdout.txt").decode().splitlines()))
        check("app visible sample counts 58/58/28/27", app_samples == [58, 58, 28, 27])
        check("app FPS/physical/pixels not asserted", all(app_native[key] is False for key in ("performance_acceptance", "physical_scanout_verified", "pixel_reference_verified")))
        failures = [name for name, passed in checks if not passed]
        print(json.dumps({"passed": not failures, "read_only": True, "storage": args.storage,
            "source": args.source, "checks": len(checks), "failures": failures,
            "manifest_sha256": digest(raw_manifest), "artifact_count": len(artifacts),
            "production": production, "native_runs": 8, "logged_presentation_lines": presentations,
            "app_test_passed": 103, "app_test_ignored": 1, "app_test_programs": 41,
            "app_native_runs": 4, "app_visible_samples": app_samples,
            "cargo_run": False, "native_run": False, "browser_run": False}, indent=2))
        return int(bool(failures))
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(json.dumps({"passed": False, "read_only": True, "storage": args.storage,
                          "source": args.source, "error": str(error)}, indent=2))
        return 1


if __name__ == "__main__":
    sys.exit(main())
