"""Copy existing records only; never build, run a probe, or change production files."""
from __future__ import annotations

import difflib
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROPOSED = ROOT / "target/reference/runtime-multi-view-proposed"
CHECKS = ROOT / "target/reference/runtime-multi-view-checks"
FROZEN = ROOT / "target/reference/windows-2026-12-11-multi-view"


def digest(data: bytes) -> str:
    return sha256(data).hexdigest()


def lf(data: bytes) -> bytes:
    return data.replace(b"\r\n", b"\n")


def write_json(name: str, value: object) -> None:
    (HERE / name).write_bytes((json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode())


def copy_tree(source: Path, dest: Path) -> None:
    for item in sorted(source.rglob("*")):
        if not item.is_file() or "__pycache__" in item.parts:
            continue
        if item.suffix.lower() == ".exe":
            raise ValueError(f"EXE is outside archive scope: {item}")
        target = dest / item.relative_to(source)
        target.parent.mkdir(parents=True, exist_ok=True)
        if target.exists() and target.read_bytes() != item.read_bytes():
            raise ValueError(f"Existing raw archive differs: {target}")
        if not target.exists():
            shutil.copyfile(item, target)


def patch(paths: list[str], before: Path, after: Path) -> bytes:
    chunks: list[str] = []
    for path in paths:
        old_path, new_path = before / path, after / path
        old = lf(old_path.read_bytes()) if old_path.exists() else b""
        new = lf(new_path.read_bytes())
        if old == new:
            continue
        chunks.append(f"diff --git a/{path} b/{path}\n")
        if not old_path.exists():
            chunks.append("new file mode 100644\n")
        chunks.extend(difflib.unified_diff(
            old.decode().splitlines(keepends=True), new.decode().splitlines(keepends=True),
            fromfile=f"a/{path}" if old_path.exists() else "/dev/null", tofile=f"b/{path}",
        ))
    return "".join(chunks).encode()


def main() -> None:
    copy_tree(PROPOSED, HERE / "initial-proposal")
    for number in range(1, 6):
        copy_tree(CHECKS / f"round-{number:03d}", HERE / "raw" / f"round-{number:03d}")
    copy_tree(CHECKS / "native-001", HERE / "native")
    (HERE / "frozen").mkdir(exist_ok=True)
    for name in ("binary.json", "source.json"):
        target = HERE / "frozen" / name
        data = (FROZEN / name).read_bytes()
        if target.exists() and target.read_bytes() != data:
            raise ValueError(f"Frozen metadata changed: {name}")
        target.write_bytes(data)

    support_path = "scripts/check-native-view-windows.py"
    support = (ROOT / support_path).read_bytes()
    support_target = HERE / "collector-support" / support_path
    support_target.parent.mkdir(parents=True, exist_ok=True)
    support_target.write_bytes(support)
    freeze_head = json.loads((FROZEN / "binary.json").read_bytes())["head"]
    committed_support = subprocess.run(["git", "show", freeze_head + ":" + support_path],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout
    write_json("collector-support/identity.json", {"path": support_path, "raw_sha256": digest(support),
        "raw_bytes": len(support), "freeze_head": freeze_head,
        "equals_freeze_head_bytes": support == committed_support,
        "execution_time_script_snapshot_was_collected": False,
        "scope": "read-only archive-time copy of the Win32 helper imported by the recorded collector"})

    proposed = json.loads((PROPOSED / "proposal.json").read_bytes())
    paths = [row["path"] for row in proposed["candidate_files"]]
    final_snapshot = json.loads((CHECKS / "round-005/source-after.json").read_bytes())
    source_rows = []
    changed = []
    for path in paths:
        data = (ROOT / path).read_bytes()
        if digest(data) != final_snapshot[path]:
            raise ValueError(f"Current production differs from final tested raw snapshot: {path}")
        for kind, saved in (("raw", data), ("lf", lf(data))):
            target = HERE / "source" / kind / path
            target.parent.mkdir(parents=True, exist_ok=True)
            if target.exists() and target.read_bytes() != saved:
                raise ValueError(f"Final source archive changed: {target}")
            target.write_bytes(saved)
        initial = (PROPOSED / "candidate" / path).read_bytes()
        if lf(initial) != lf(data):
            changed.append(path)
        source_rows.append({"path": path, "raw_bytes": len(data), "raw_sha256": digest(data),
                            "lf_bytes": len(lf(data)), "lf_sha256": digest(lf(data)),
                            "initial_candidate_raw_sha256": digest(initial)})
    write_json("source-manifest.json", {"scope": "final ten owned production paths", "files": source_rows,
        "initial_candidate_changed_paths": changed,
        "baseline_head": proposed["head"],
        "freeze_head": json.loads((FROZEN / "binary.json").read_bytes())["head"],
        "raw_snapshot_path": "raw/round-005/source-after.json"})
    (HERE / "final.patch").write_bytes(patch(paths, PROPOSED / "patch-base", HERE / "source/lf"))
    (HERE / "initial-to-final.patch").write_bytes(patch(paths, PROPOSED / "candidate", HERE / "source/lf"))
    patch_checks = []
    for name in ("final", "initial-to-final"):
        command = ["git", "apply", "--check", "--reverse", "--whitespace=error-all", "--", str(HERE / (name + ".patch"))]
        result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        target = HERE / "patch-validation"
        target.mkdir(exist_ok=True)
        (target / (name + ".stdout.txt")).write_bytes(result.stdout)
        (target / (name + ".stderr.txt")).write_bytes(result.stderr)
        patch_checks.append({"command": command, "exit_code": result.returncode,
            "name": name, "stdout_sha256": digest(result.stdout), "stderr_sha256": digest(result.stderr),
            "scope": "git apply --check --reverse only; no production mutation"})
    write_json("patch-validation/checks.json", patch_checks)
    if any(row["exit_code"] for row in patch_checks):
        raise ValueError("Read-only reverse patch check failed; raw output retained")

    text = (CHECKS / "round-005/platform-runtime-tests.txt").read_text(encoding="utf-8")
    programs = []
    crate = "apex-platform"
    program = ""
    for line in text.splitlines():
        if "Running " in line:
            program = line.strip()
            if "apex_runtime-" in line:
                crate = "apex-runtime"
        match = re.search(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out", line)
        if match:
            programs.append({"crate": crate, "program": program,
                **dict(zip(("passed", "failed", "ignored", "measured", "filtered_out"), map(int, match.groups())))})
    groups = {}
    for name in ("apex-platform", "apex-runtime"):
        selected = [row for row in programs if row["crate"] == name]
        groups[name] = {"programs": len(selected), **{key: sum(row[key] for row in selected)
                      for key in ("passed", "failed", "ignored", "measured", "filtered_out")}}
    write_json("test-summary.json", {"source": "raw/round-005/platform-runtime-tests.txt",
        "crate_totals": groups, "programs": programs, "program_count": len(programs),
        "ignored_tests": [
            {"name": "clipboard::tests::windows_native_image_roundtrip_preserves_rgba_and_rejects_bad_pixels",
             "reason": "Run through scripts/test-clipboard-windows.ps1 to preserve the user's clipboard"},
            {"name": "desktop::tests::hidden_native_window_routes_callbacks_dispatch_tasks_and_closes_with_a_deadline",
             "reason": "requires a Windows desktop session; creates only hidden windows"}]})

    rounds = []
    for number in range(1, 6):
        folder = CHECKS / f"round-{number:03d}"
        before = json.loads((folder / "source-before.json").read_bytes())
        after = json.loads((folder / "source-after.json").read_bytes())
        rounds.append({"round": number, "checks": json.loads((folder / "checks.json").read_bytes()),
                       "source_file_count": len(before), "before_equals_after": before == after})
    frozen_source = json.loads((FROZEN / "source.json").read_bytes())
    write_json("checks-summary.json", {"rounds": rounds,
        "round_005_source_equals_frozen": final_snapshot == frozen_source,
        "frozen_source_count": len(frozen_source),
        "failures_retained": [
            {"round": 1, "path": "crates/apex-runtime/src/view.rs:391", "lint": "type_complexity"},
            {"round": 2, "path": "crates/apex-runtime/src/view.rs:551", "lint": "let_and_return"},
            {"round": 3, "path": "crates/apex-runtime/examples/multi_view.rs:327", "lint": "int_plus_one"},
            {"round": 4, "path": "crates/apex-runtime/src/view.rs:580", "lint": "panic"}],
        "later_apex_app_regression": "app-current/round-004; independently recorded on the same frozen source"})

    native = json.loads((CHECKS / "native-001/summary.json").read_bytes())
    native_rows = []
    for record in native["records"]:
        folder = CHECKS / "native-001" / f"{record['backend_requested']}-{record['mode']}"
        stdout = (folder / "stdout.txt").read_text(encoding="utf-8")
        windows = record["visible_owned_windows"]
        native_rows.append({"backend": record["backend_requested"], "mode": record["mode"],
            "exit_code": record["exit_code"], "timed_out": record["timed_out"], "passed": record["passed"],
            "observed_distinct_hwnds": len({row["hwnd"] for row in windows}),
            "observed_pids": sorted({row["pid"] for row in windows}), "windows": windows,
            "logged_presentation_lines": sum(line.startswith("present window=") for line in stdout.splitlines()),
            "logged_final_lines": [line for line in stdout.splitlines() if line.startswith("final window=")],
            "pass_lines": [line for line in stdout.splitlines() if line.startswith("PASS ")]})
    write_json("native-summary.json", {"records": native_rows, "actual_processes": len(native_rows),
        "all_exit_zero": all(row["exit_code"] == 0 for row in native_rows),
        "every_run_observed_two_distinct_windows_one_pid": all(row["observed_distinct_hwnds"] == 2 and len(row["observed_pids"]) == 1 for row in native_rows),
        "logged_presentation_lines": sum(row["logged_presentation_lines"] for row in native_rows),
        "failure_probe_exact_presentation_counts": None,
        "failure_probe_assertion_minimum_first_window_presentations": 6,
        "idle_draw_branch_proved_by_lifecycle": False,
        "zero_duplicate_presentations_proved": False,
        "performance_acceptance": False, "physical_scanout_verified": False, "pixel_reference_verified": False})

    app_checks = ROOT / "target/reference/cpui-fluent-binding-checks"
    app_proposed = ROOT / "target/reference/cpui-fluent-binding-proposed"
    app_frozen = ROOT / "target/reference/windows-2026-12-11-fluent-binding-v4"
    copy_tree(app_checks / "round-004", HERE / "app-current/round-004")
    copy_tree(app_checks / "native-003", HERE / "app-current/native-003")
    for source_folder, dest_folder, names in (
        (app_frozen, "app-current/frozen", ("binary.json", "source.json")),
        (app_proposed, "app-current/runners", ("run-checks.py", "freeze-binary.py", "collect-native.py")),
    ):
        for name in names:
            target = HERE / dest_folder / name
            target.parent.mkdir(parents=True, exist_ok=True)
            data = (source_folder / name).read_bytes()
            if target.exists() and target.read_bytes() != data:
                raise ValueError(f"App current raw record changed: {target}")
            target.write_bytes(data)
    app_source = json.loads((app_frozen / "source.json").read_bytes())
    app_before = json.loads((app_checks / "round-004/source-before.json").read_bytes())
    app_after = json.loads((app_checks / "round-004/source-after.json").read_bytes())
    if not (app_before == app_after == app_source == frozen_source):
        raise ValueError("App and multi-view frozen source identities are not equal")
    app_source_rows = []
    for suffix in ("Cargo.toml", "src/lib.rs", "src/fluent_i18n.rs", "src/fluent_i18n/binding.rs", "tests/fluent_binding.rs", "examples/fluent_view.rs"):
        path = "crates/apex-app/" + suffix
        data = (ROOT / path).read_bytes()
        if digest(data) != app_source[path]:
            raise ValueError(f"App source differs from tested snapshot: {path}")
        for kind, saved in (("raw", data), ("lf", lf(data))):
            target = HERE / "app-current/source" / kind / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(saved)
        app_source_rows.append({"path": path, "raw_bytes": len(data), "raw_sha256": digest(data),
                               "lf_bytes": len(lf(data)), "lf_sha256": digest(lf(data))})
    write_json("app-current/source-manifest.json", {"files": app_source_rows, "scope": "six unchanged Fluent binding production paths at current runtime capture"})
    app_test_text = (app_checks / "round-004/app-tests.txt").read_text(encoding="utf-8")
    app_test_rows = [tuple(map(int, match.groups())) for match in re.finditer(
        r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out", app_test_text)]
    app_native = json.loads((app_checks / "native-003/summary.json").read_bytes())
    app_rows = []
    for row in app_native["records"]:
        name = row["backend_requested"] + ("-register-race" if row["register_race"] else "-normal")
        lines = (app_checks / "native-003" / name / "stdout.txt").read_text(encoding="utf-8").splitlines()
        app_rows.append({"name": name, "exit_code": row["exit_code"], "passed": row["passed"],
            "timed_out": row["timed_out"], "visible_owned_samples": len(row["visible_owned_window_samples"]),
            "pids": sorted({item["pid"] for item in row["visible_owned_window_samples"]}),
            "hwnds": sorted({item["hwnd"] for item in row["visible_owned_window_samples"]}),
            "logged_presentation_lines": sum(line.startswith("present phase=") for line in lines),
            "pass_lines": [line for line in lines if line.startswith("PASS ")]})
    write_json("app-current/summary.json", {"checks": json.loads((app_checks / "round-004/checks.json").read_bytes()),
        "source_count": len(app_source), "source_before_equals_after": app_before == app_after,
        "source_equals_multi_view_frozen": app_source == frozen_source,
        "source_snapshot_bytes_equal_multi_view_frozen": (app_frozen / "source.json").read_bytes() == (FROZEN / "source.json").read_bytes(),
        "test_programs": len(app_test_rows), **{key: sum(row[index] for row in app_test_rows) for index, key in enumerate(("passed", "failed", "ignored", "measured", "filtered_out"))},
        "native_records": app_rows, "native_runs": len(app_rows),
        "old_fluent_binding_archive_updated": False,
        "performance_acceptance": False, "physical_scanout_verified": False, "pixel_reference_verified": False})

    artifacts = []
    for item in sorted(HERE.rglob("*")):
        if not item.is_file() or item.name in ("manifest.json", "manifest.sha256") or "__pycache__" in item.parts:
            continue
        data = item.read_bytes()
        artifacts.append({"path": item.relative_to(HERE).as_posix(), "bytes": len(data), "sha256": digest(data)})
    write_json("manifest.json", {"schema": 1, "scope": "Windows native multi-view functional evidence archive",
        "artifact_count": len(artifacts), "artifact_bytes": sum(row["bytes"] for row in artifacts),
        "artifacts": artifacts, "exe_files_archived": False,
        "producer": "prepare-archive.py copies existing records; no Cargo/native/browser execution"})
    manifest = (HERE / "manifest.json").read_bytes()
    (HERE / "manifest.sha256").write_bytes((digest(manifest) + "  manifest.json\n").encode())
    print(json.dumps({"artifact_count": len(artifacts), "artifact_bytes": sum(row["bytes"] for row in artifacts),
        "manifest_sha256": digest(manifest), "test_totals": groups, "native_runs": len(native_rows),
        "logged_presentation_lines": sum(row["logged_presentation_lines"] for row in native_rows),
        "initial_candidate_changed_paths": changed}, indent=2))


if __name__ == "__main__":
    main()
