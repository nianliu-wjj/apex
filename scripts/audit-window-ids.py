"""Read-only Windows window-ID source/storage and raw validation audit."""
import argparse
import difflib
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

PREFIX = "evidence/validation/windows-2026-12-12-window-ids"
MANIFEST_SHA = "eab86a8454c4e97639bb942c1ef11e6225581630be098578319b75fb6bed775f"
SOURCE_SHA = "1ca35d7de8944d9b066af693013b7ddd4b5652e59698fb54e8e19fcdd63bbb73"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def safe(name):
    require(name and not name.startswith("/") and "\\" not in name and ":" not in name
            and all(part not in ("", ".", "..") for part in name.split("/")), "unsafe path")
    return name


class Reader:
    def __init__(self, root, source="worktree"):
        self.root, self.source = root.resolve(), source

    def git(self, *args):
        run = subprocess.run(["git", "-c", "core.fsmonitor=false", "-C", str(self.root), *args], capture_output=True, check=False)
        require(run.returncode == 0, "Git read failed: " + run.stderr.decode("utf-8", "replace"))
        return run.stdout

    def project(self, name):
        name = safe(name)
        if self.source == "index":
            return self.git("show", ":" + name)
        if self.source == "head":
            return self.git("show", "HEAD:" + name)
        path = self.root / name
        require(not path.is_symlink() and path.resolve().is_relative_to(self.root), "source escaped root")
        return path.read_bytes()

    def read(self, name):
        return self.project(PREFIX + "/" + safe(name))

    def paths(self):
        if self.source == "worktree":
            base, result = self.root / PREFIX, set()
            for path in base.rglob("*"):
                require(not path.is_symlink() and path.resolve().is_relative_to(base.resolve()), "artifact symlink/escape")
                if path.is_file():
                    result.add(path.relative_to(base).as_posix())
            return result
        args = ("ls-files", "--stage", "-z", "--", PREFIX) if self.source == "index" else ("ls-tree", "-r", "-z", "HEAD", "--", PREFIX)
        result = set()
        for row in self.git(*args).split(b"\0"):
            if not row:
                continue
            meta, name = row.split(b"\t", 1)
            fields = meta.split()
            require(len(fields) == 3 and fields[0] == b"100644"
                    and (fields[2] == b"0" if self.source == "index" else fields[1] == b"blob"), "unmerged/nonregular artifact")
            name = name.decode("utf-8")
            require(name.startswith(PREFIX + "/"), "artifact escaped scope")
            relative = safe(name[len(PREFIX) + 1:])
            require(relative not in result, "duplicate artifact")
            result.add(relative)
        return result


def tests_from_raw(raw):
    text = raw.decode("utf-8")
    pattern = r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out;"
    rows = [{"status": row[0], **dict(zip(("passed", "failed", "ignored", "measured", "filtered"), map(int, row[1:])))}
            for row in re.findall(pattern, text, re.MULTILINE)]
    return {"test_result_count": len(rows), "running_program_headers": len(re.findall(r"^\s+Running ", text, re.MULTILINE)),
            **{key: sum(row[key] for row in rows) for key in ("passed", "failed", "ignored", "measured", "filtered")}, "results": rows}


def labels_from_raw(raw):
    result = {"1": [], "2": []}
    for window, encoded in re.findall(r'^present window=([12]) label=("(?:[^"\\]|\\.)*") revision=', raw.decode("utf-8"), re.MULTILINE):
        label = json.loads(encoded)
        if not result[window] or result[window][-1] != label:
            result[window].append(label)
    return result


def final_patch(reader, owned):
    patch = ""
    for row in owned:
        name = row["path"]
        old = reader.read("original-proposal/base/" + name).replace(b"\r\n", b"\n").decode() if row["base"] else ""
        new = reader.read("owned-lf/" + name).decode()
        patch += f"diff --git a/{name} b/{name}\n"
        if row["base"] is None:
            patch += "new file mode 100644\n"
        patch += "".join(difflib.unified_diff(old.splitlines(keepends=True), new.splitlines(keepends=True),
            fromfile="a/" + name if row["base"] else "/dev/null", tofile="b/" + name))
    return patch.encode()


def derive(reader):
    load = lambda name: json.loads(reader.read(name))
    ids = load("frozen/window-ids/binary.json")
    fluent = load("frozen/fluent-multi/binary.json")
    snapshots = []
    for name in ("frozen/window-ids/source.json", "frozen/fluent-multi/source.json",
                 "checks/round-001/source-before.json", "checks/round-001/source-after.json",
                 "checks/round-002/source-before.json", "checks/round-002/source-after.json"):
        raw = reader.read(name)
        snapshots.append(json.loads(raw))
        require(sha256(raw).hexdigest() == SOURCE_SHA, "raw 676 source snapshot differs: " + name)
    require(all(snapshot == snapshots[0] and len(snapshot) == 676 for snapshot in snapshots), "source snapshots disagree")
    require(ids["source_file_count"] == fluent["source_file_count"] == 676
            and ids["source_snapshot_sha256"] == fluent["source_snapshot_sha256"] == SOURCE_SHA
            and ids["build_exit_code"] == fluent["build_exit_code"] == 0, "frozen builds/source identity differs")
    rounds = {}
    for round_name in ("round-001", "round-002"):
        checks = load("checks/" + round_name + "/checks.json")
        result = []
        for check in checks:
            raw = reader.read("checks/" + round_name + "/" + check["name"] + ".txt")
            require(sha256(raw).hexdigest() == check["raw_sha256"] and check["source_unchanged"] is True, "raw check/source differs")
            result.append({"name": check["name"], "exit_code": check["exit_code"], "raw_tests": tests_from_raw(raw)})
        rounds[round_name] = result
    require([row["exit_code"] for row in rounds["round-001"]] == [0, 101], "first attempt failure omitted")
    crash = reader.read("checks/round-001/platform-runtime-app-tests.txt")
    require(b"0xc0000005, STATUS_ACCESS_VIOLATION" in crash, "first compiler crash raw lost")
    require(len(rounds["round-002"]) == 7 and all(row["exit_code"] == 0 for row in rounds["round-002"]), "final seven checks incomplete")
    final_checks = {row["name"]: row for row in rounds["round-002"]}
    require(final_checks["id-boundary-tests"]["raw_tests"]["passed"] == 12
            and final_checks["hidden-native-test"]["raw_tests"]["passed"] == 1, "focused/hidden raw counts differ")
    suite = final_checks["platform-runtime-app-tests"]["raw_tests"]
    require(suite["passed"] == 339 and suite["ignored"] == 3 and suite["failed"] == 0
            and suite["test_result_count"] == suite["running_program_headers"] == 105, "final suite raw totals differ")
    ids_native = []
    expected_pairs = {(backend, mode) for backend in ("gpu", "software") for mode in ("lifecycle", "ready", "frame", "close-queue")}
    for backend, mode in sorted(expected_pairs):
        folder = "native/window-ids/" + backend + "-" + mode
        record, raw = load(folder + "/result.json"), reader.read(folder + "/stdout.txt").decode()
        require(record["backend_requested"] == backend and record["mode"] == mode and record["exit_code"] == 0
                and record["timed_out"] is False and record["passed"] is True, "native window result failed")
        binary = "multi_view" if mode == "lifecycle" else "multi_view_failure"
        require(record["binary_sha256"] == ids["binaries"][binary]["sha256"], "native binary differs")
        backend_name = "Gpu" if backend == "gpu" else "Software"
        marker = "PASS actual-two-windows" if mode == "lifecycle" else "PASS actual-dynamic-window failure=" + {"ready": "Ready", "frame": "Frame", "close-queue": "CloseQueue"}[mode]
        require(marker in raw and "backend=" + backend_name in raw, "native raw success marker differs")
        windows = record["visible_owned_windows"]
        titles = {row["title"] for row in windows}
        required = {"Apex multi-view first", "Apex multi-view second"} if mode == "lifecycle" else {"Apex failure first"}
        require(required <= titles and windows and len({row["hwnd"] for row in windows}) == len(windows)
                and len({row["pid"] for row in windows}) == 1, "native owned HWND witnesses differ")
        require(all(row["pid"] > 0 and row["hwnd"] > 0 and row["samples"] > 0 and row["dpi"] > 0
                    and all(value > 0 for value in row["client"]) for row in windows), "native window geometry/witness invalid")
        if mode == "lifecycle":
            require("final window=1 " in raw and "final window=2 " in raw, "final per-window stats missing")
        ids_native.append({"backend": backend, "mode": mode, "exit_code": 0,
                           "visible_owned_windows": len(windows), "stdout_verified": True})
    require(load("native/window-ids/summary.json")["records"] == [load("native/window-ids/" + backend + "-" + mode + "/result.json")
            for backend in ("gpu", "software") for mode in ("lifecycle", "ready", "frame", "close-queue")], "native IDs summary disagrees")
    fluent_native = []
    expected_labels = {"1": ["English", "Français", "Updated Français"],
                       "2": ["English", "Français", "Updated Français", "English", "After-close English", "After-close Français"]}
    for backend in ("gpu", "software"):
        folder = "native/fluent-multi/" + backend
        record, raw = load(folder + "/result.json"), reader.read(folder + "/stdout.txt")
        labels = labels_from_raw(raw)
        require(record["backend_requested"] == backend and record["exit_code"] == 0 and record["timed_out"] is False
                and record["passed"] is True and record["binary_sha256"] == fluent["sha256"], "Fluent result/binary differs")
        require(labels == expected_labels == record["mounted_label_sequences_from_stdout"], "mounted Fluent raw labels differ")
        quiet = re.search(rb'^idle200 revision=\d+ callbacks_before=(\[[\d, ]+\]) callbacks_after=(\[[\d, ]+\])', raw, re.MULTILINE)
        require(quiet is not None and json.loads(quiet.group(1)) == json.loads(quiet.group(2))
                and record["idle200_callback_counts_unchanged"] is True, "idle callback evidence differs")
        require(record["distinct_simultaneous_hwnd_samples"] and record["second_only_after_both_samples"], "shared two-window witnesses missing")
        require(all(row["pid"] == record["pid"] and row["first_hwnd"] != row["second_hwnd"]
                    for row in record["distinct_simultaneous_hwnd_samples"]), "simultaneous HWND/PID mismatch")
        require(all(row["pid"] == record["pid"] and row["logical_id"] == 2 and row["visible"] is True
                    for row in record["second_only_after_both_samples"]), "remaining second-window witnesses differ")
        marker = b"PASS shared-fluent actual-two-windows registration-race same-revision idle-200ms local-first-close second-continues closed-weaks backend="
        require(marker + (b"Gpu" if backend == "gpu" else b"Software") in raw
                and b"raw=FrameStats" in raw and b"final window=1 " in raw and b"final window=2 " in raw, "Fluent final raw statistics missing")
        fluent_native.append({"backend": backend, "exit_code": 0, "mounted_labels": labels,
            "idle200_callbacks_unchanged": True, "idle_zero_present_claimed": False})
    for name in ("native/window-ids/summary.json", "native/fluent-multi/summary.json"):
        summary = load(name)
        require(summary["passed"] is True and summary["performance_acceptance"] is False
                and summary["physical_scanout_verified"] is False and summary["pixel_reference_verified"] is False, "native scope expanded")
    require(load("native/fluent-multi/summary.json")["records"] == [load("native/fluent-multi/" + backend + "/result.json") for backend in ("gpu", "software")], "Fluent summary differs")
    require(sha256(reader.read("helpers/check-native-view-windows.py")).hexdigest() == fluent["win32_helper_sha256"], "Win32 helper differs from frozen identity")
    return {"source_file_count": 676, "source_snapshot_sha256": SOURCE_SHA, "all_six_source_snapshots_identical": True,
            "rounds": rounds, "first_failure": "rustc 0xc0000005 STATUS_ACCESS_VIOLATION; Cargo exit101; retained",
            "native_window_ids": ids_native, "native_shared_fluent": fluent_native,
            "windows_boundary_stage_validated": True, "performance_acceptance": False,
            "physical_scanout_verified": False, "pixel_reference_verified": False, "whole_goal_acceptance": False}


def verify(root, source="worktree", production_root=None):
    reader = Reader(root, source)
    production = Reader(production_root or root, source)
    raw_manifest = reader.read("artifact-manifest.json")
    require(sha256(raw_manifest).hexdigest() == MANIFEST_SHA, "fixed manifest hash differs")
    records = json.loads(raw_manifest)["files"]
    names = {safe(row["path"]) for row in records}
    require(len(names) == len(records) and reader.paths() == {*names, "artifact-manifest.json"}, "artifact set differs")
    for row in records:
        raw = reader.read(row["path"])
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], "raw artifact differs: " + row["path"])
    original = json.loads(reader.read("original-proposal/manifest.json"))["artifacts"]
    require(len(original) == 40, "original proposal denominator changed")
    for row in original:
        raw = reader.read("original-proposal/" + row["path"])
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], "original 40 raw identity differs")
    require({name.removeprefix("original-proposal/") for name in names if name.startswith("original-proposal/")}
            == {row["path"] for row in original} | {"manifest.json"}, "original proposal file set differs")
    for row in json.loads(reader.read("helper-identity.json"))["helpers"]:
        raw = reader.read("helpers/" + row["file"])
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], "captured helper identity differs")
    identity = json.loads(reader.read("owned-source-identity.json"))
    require(identity["owned_source_before_after_identical"] is True and len(identity["owned_paths"]) == 4
            and identity["whole_worktree_identity"] is False, "owned capture scope differs")
    frozen = json.loads(reader.read("frozen/window-ids/source.json"))
    for row in identity["owned_paths"]:
        raw, lf = reader.read("owned-source/" + row["path"]), reader.read("owned-lf/" + row["path"])
        require(sha256(raw).hexdigest() == row["raw_sha256"] == frozen[row["path"]]
                and sha256(lf).hexdigest() == row["lf_sha256"] and raw.replace(b"\r\n", b"\n") == lf,
                "captured owned raw/LF differs")
        require(reader.read("original-proposal/candidate/" + row["path"]).replace(b"\r\n", b"\n") == lf,
                "final production differs from original LF candidate")
        require(sha256(production.project(row["path"]).replace(b"\r\n", b"\n")).hexdigest() == row["lf_sha256"],
                "current four owned source LF differs: " + row["path"])
    patch = final_patch(reader, identity["owned_paths"])
    require(patch == reader.read("final-production.patch") == reader.read("original-proposal/changes.patch").replace(b"\r\n", b"\n"),
            "final patch versus original base differs")
    result = derive(reader)
    require(result == json.loads(reader.read("test-summary.json")), "derived raw test summary differs")
    return {"source": source, "artifact_count": len(records), "all_raw_artifacts_verified": True,
            "owned_source_lf_verified": 4, "original_proposal_artifacts_verified": 40, **result}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--source", choices=("worktree", "index", "head"), default="worktree")
    parser.add_argument("--production-root", type=Path, help="separate production root for target-only candidate validation")
    args = parser.parse_args()
    print(json.dumps(verify(args.root, args.source, args.production_root), indent=2))
