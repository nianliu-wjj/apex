"""Read-only scoped Windows source/storage and raw functional evidence audit."""
import argparse
import difflib
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import subprocess

PREFIX = "evidence/parity/floem/scoped-windows"
MANIFEST_SHA = "d31a91843dce95c4a6a6cb9c57aaf8c4329f7a3696efb59df26d5f554aa233ab"
SOURCE_SHA = "b7316c3be0d02d5aba4def020a82d2415d9170dbb3b794174499277511421e3b"
ORIGINALS = {
    "channel": (63, "53879a73ec1e63eee5189d0e063496adada776a3c3f8b7761bcfbf4ae3125a7d"),
    "review": (34, "1b7eca956f143f8432ef3637b4fb5e69d617697bb8e685fc6dfb704dffdb151c"),
    "native": (18, "9d48a6a7e7f8c38e6f453b1da8182f74709d4c62b36ec5eb2b8c2577b02b94c7"),
}
OWNED = [
    "crates/apex-reactive/src/cascade.rs", "crates/apex-reactive/src/reactive.rs",
    "crates/apex-reactive/tests/cascade_and_bridges.rs", "crates/apex-reactive/tests/scoped_signal.rs",
    "crates/apex-runtime/src/lib.rs", "crates/apex-runtime/src/view.rs", "crates/apex-runtime/src/ext_event.rs",
    "crates/apex-runtime/src/ext_event_tests.rs", "crates/apex-runtime/tests/scoped_channels.rs",
    "crates/apex-runtime/examples/scoped_multi_view.rs",
]
ROUND_SHAS = [
    "16b29ddfa2003efc65f0682896072eec87ea8bbfdbdc1e8056f3a17c48e9701a",
    "445ffcd2279834423f4909139af56760c8b1e734950d30118cf1bc3c2c4b653f",
    "0792ebaea6361152c77a0c402ae25d49cefe8bbaffddde0d86bebb00a516045a",
    "0e982e5eda2ae1d7e52faee9101a8753d361183fe1c197e6c2d7a1bad70064b7",
    "596581737c3092281ff66c60c73f54d893edf62793943cd0d80437d5d94c5647",
    SOURCE_SHA,
]
CHECK_NAMES = ["type-check", "regression-tests", "clippy", "scoped-native-build", "fluent-native-build", "owned-format"]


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
                    result.add(safe(path.relative_to(base).as_posix()))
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
    rows = [{"status": row[0], **dict(zip(("passed", "failed", "ignored", "measured", "filtered"), map(int, row[1:]))) }
            for row in re.findall(pattern, text, re.MULTILINE)]
    return {"test_result_count": len(rows), "running_program_headers": len(re.findall(r"^\s+Running ", text, re.MULTILINE)),
            **{key: sum(row[key] for row in rows) for key in ("passed", "failed", "ignored", "measured", "filtered")}, "results": rows}


def final_patch(reader, owned):
    patch = ""
    for row in owned:
        name = row["path"]
        old = reader.read(row["base_archive_path"]).replace(b"\r\n", b"\n").decode() if row["base"] else ""
        new = reader.read("owned-lf/" + name).decode()
        patch += f"diff --git a/{name} b/{name}\n"
        if row["base"] is None:
            patch += "new file mode 100644\n"
        patch += "".join(difflib.unified_diff(old.splitlines(keepends=True), new.splitlines(keepends=True),
            fromfile="a/" + name if row["base"] else "/dev/null", tofile="b/" + name))
    return patch.encode()


def labels_from_raw(raw, suffix):
    result = {"1": [], "2": []}
    pattern = r'^present window=([12]) label=("(?:[^"\\]|\\.)*") ' + suffix
    for window, encoded in re.findall(pattern, raw.decode("utf-8"), re.MULTILINE):
        label = json.loads(encoded)
        if not result[window] or result[window][-1] != label:
            result[window].append(label)
    return result


def scoped_stdout(raw, backend):
    text = raw.decode("utf-8")
    labels = labels_from_raw(raw, "created=")
    expected = {"1": ["window 1 action 1 created None updated None", "window 1 action 2 created Some(4) updated Some(8)"],
                "2": ["window 2 action 1 created None updated None", "window 2 action 2 created Some(14) updated Some(18)", "window 2 action 3 created Some(15) updated Some(20)"]}
    require(labels == expected, "scoped mounted label sequence differs")
    finals = {}
    for match in re.finditer(r'^final window=([12]) labels=(\[.*?\]) created=(\[[\d, ]*\]) updated=(\[[\d, ]*\]) frames=(\d+) gpu=(\d+) raw=(.+)$', text, re.MULTILINE):
        logical = match.group(1)
        require(logical not in finals, "duplicate scoped final")
        finals[logical] = {"labels": json.loads(match.group(2)), "created": json.loads(match.group(3)),
            "updated": json.loads(match.group(4)), "frames": int(match.group(5)),
            "gpu_submissions": int(match.group(6)), "raw_frame_stats": match.group(7)}
    require(set(finals) == {"1", "2"}, "missing scoped final")
    for logical, created, updated in (("1", [3, 3, 4], [7, 7, 8]), ("2", [13, 13, 14, 15], [17, 17, 18, 19, 19, 20])):
        final = finals[logical]
        require(final["labels"] == labels[logical] and final["created"] == created and final["updated"] == updated, "FIFO/equal writes differ")
        require(final["frames"] > 0 and ((backend == "gpu") == (final["gpu_submissions"] > 0))
                and final["raw_frame_stats"].startswith("FrameStats {"), "scoped final backend/statistics differs")
        require(text.count("burst window=" + logical + " requested=8") == 1, "scoped burst missing")
        require(text.count("late-rejected window=" + logical + " payload=9") == 1, "late sender rejection missing")
        require(text.count("closed window=" + logical) == 1, "scoped closure missing")
    positions = [text.index(marker) for marker in ("closed window=1", "late-rejected window=1 payload=9",
        'present window=2 label="window 2 action 3', "closed window=2", "late-rejected window=2 payload=9", "final window=1", "final window=2")]
    require(positions == sorted(positions), "first-close/second-continues sequence differs")
    marker = "PASS scoped-multi actual-two-windows pre-ready post-empty-sync non-clone-non-eq fifo-equal burst local-close second-continues late-rejected closed-weaks backend=" + ("Gpu" if backend == "gpu" else "Software")
    require(text.splitlines()[-1] == marker, "scoped closed-weaks final marker missing")
    return {"labels": labels, "finals": finals, "errors": [], "passed": True}


def scoped_hwnds(record):
    pid = record["pid"]
    require(isinstance(pid, int) and pid > 0 and record["samples"], "scoped owned PID/samples missing")
    simultaneous, remaining = [], []
    last = [-1, -1]
    for row in record["samples"]:
        require(len(row) == 2 and [item["logical_id"] for item in row] == [1, 2], "scoped logical sample pair differs")
        visible = []
        for index, item in enumerate(row):
            require(item["expected_pid"] == pid and math.isfinite(item["t_ms"]) and item["t_ms"] >= last[index], "scoped PID/time differs")
            last[index] = item["t_ms"]
            owned = (item["is_window"] and item["hwnd"] > 0 and item["owner_query_ok"] and item["owner_pid"] == pid
                and item["client_query_ok"] and item["visible"] and item["dpi"] > 0 and len(item["client"]) == 2 and all(value > 0 for value in item["client"]))
            require(item["visible_owned"] is bool(owned), "scoped visible_owned disagrees with raw fields")
            visible.append(bool(owned))
        if all(visible) and row[0]["hwnd"] != row[1]["hwnd"]:
            simultaneous.append(row)
        if simultaneous and not row[0]["is_window"] and visible[1]:
            remaining.append(row)
    require(simultaneous and remaining and simultaneous == record["distinct_simultaneous_hwnd_samples"]
            and remaining == record["first_destroyed_second_visible_samples"], "scoped HWND witnesses differ from complete samples")
    require(remaining[0][1]["t_ms"] > simultaneous[0][1]["t_ms"], "scoped remaining precedes simultaneous")
    return {"complete_sample_pairs": len(record["samples"]), "distinct_simultaneous_samples": len(simultaneous),
            "first_destroyed_second_visible_samples": len(remaining), "owned_pid": pid,
            "distinct_hwnds": sorted({item["hwnd"] for row in simultaneous for item in row})}


def fluent_stdout(raw, backend):
    text = raw.decode("utf-8")
    labels = labels_from_raw(raw, "revision=")
    expected = {"1": ["English", "Français", "Updated Français"],
                "2": ["English", "Français", "Updated Français", "English", "After-close English", "After-close Français"]}
    require(labels == expected, "Fluent mounted labels differ")
    quiet = re.search(r'^idle200 revision=(\d+) callbacks_before=(\[[\d, ]+\]) callbacks_after=(\[[\d, ]+\])', text, re.MULTILINE)
    require(quiet is not None and quiet.group(1) == "4" and json.loads(quiet.group(2)) == json.loads(quiet.group(3)), "Fluent idle callbacks differ")
    revisions = {"1": [], "2": []}
    for window, encoded, revision in re.findall(r'^present window=([12]) label=("(?:[^"\\]|\\.)*") revision=(\d+)', text, re.MULTILINE):
        value = [json.loads(encoded), int(revision)]
        if not revisions[window] or revisions[window][-1] != value:
            revisions[window].append(value)
    require(revisions == {"1": [["English", 2], ["Français", 3], ["Updated Français", 4]],
        "2": [["English", 2], ["Français", 3], ["Updated Français", 4], ["English", 5], ["After-close English", 6], ["After-close Français", 7]]}, "Fluent same-revision progression differs")
    finals = {}
    for window, frames, gpu, rest in re.findall(r'^final window=([12]) frames=(\d+) gpu=(\d+) (.+)$', text, re.MULTILINE):
        require(window not in finals and int(frames) > 0 and ((backend == "gpu") == (int(gpu) > 0)) and "raw=FrameStats {" in rest, "Fluent final counters/backend differs")
        finals[window] = {"frames": int(frames), "gpu_submissions": int(gpu)}
    require(set(finals) == {"1", "2"}, "Fluent final windows missing")
    marker = "PASS shared-fluent actual-two-windows registration-race same-revision idle-200ms local-first-close second-continues closed-weaks backend=" + ("Gpu" if backend == "gpu" else "Software")
    require(text.splitlines()[-1] == marker, "Fluent closed-weaks final marker missing")
    return {"mounted_labels": labels, "mounted_revisions": revisions, "idle200_callback_counts": json.loads(quiet.group(2)), "finals": finals}


def fluent_hwnds(record):
    pid, observed = record["pid"], record["visible_owned_window_samples"]
    require(isinstance(pid, int) and pid > 0 and set(observed) == {"1", "2"}, "Fluent PID/logical scope differs")
    for logical in ("1", "2"):
        require(observed[logical], "Fluent visible window missing")
        last = -1
        for row in observed[logical]:
            require(row["logical_id"] == int(logical) and row["pid"] == pid and row["hwnd"] > 0
                and row["title"] == f"Apex FluentMulti/{logical}/{pid}" and row["visible"] is True and row["dpi"] > 0
                and len(row["client"]) == 2 and all(value > 0 for value in row["client"]) and math.isfinite(row["t_ms"]) and row["t_ms"] >= last, "Fluent raw owned window sample differs")
            last = row["t_ms"]
    simultaneous, remaining = record["distinct_simultaneous_hwnd_samples"], record["second_only_after_both_samples"]
    require(simultaneous and remaining, "Fluent simultaneous/remaining samples missing")
    for row in simultaneous:
        require(row["pid"] == pid and row["first_hwnd"] > 0 and row["second_hwnd"] > 0
                and row["first_hwnd"] != row["second_hwnd"], "Fluent simultaneous HWND alias/PID differs")
        require(any(item["hwnd"] == row["second_hwnd"] and item["t_ms"] == row["t_ms"] for item in observed["2"])
            and any(item["hwnd"] == row["first_hwnd"] and 0 <= row["t_ms"] - item["t_ms"] < 10 for item in observed["1"]), "Fluent simultaneous pair lacks raw visible witnesses")
    for row in remaining:
        require(row in observed["2"] and row["t_ms"] > max(item["t_ms"] for item in observed["1"])
                and row["t_ms"] > simultaneous[0]["t_ms"], "Fluent remaining sample lacks raw second-only chronology")
    return {"visible_owned_samples": {logical: len(observed[logical]) for logical in ("1", "2")},
        "distinct_simultaneous_samples": len(simultaneous), "second_only_after_both_samples": len(remaining),
        "owned_pid": pid, "distinct_hwnds": sorted({row[key] for row in simultaneous for key in ("first_hwnd", "second_hwnd")}),
        "first_absence_contract": "Fluent collector stores positive visible samples; chronology verifies no later first-window positive sample, without adding IsWindow(false) evidence"}


def narrow(record):
    require(all(record[key] is False for key in ("performance_acceptance", "physical_scanout_verified", "pixel_reference_verified")), "native acceptance scope expanded")


def derive(reader):
    load = lambda name: json.loads(reader.read(name))
    binaries = {name: load("frozen/" + name + "/binary.json") for name in ("scoped-multi", "fluent-multi")}
    rehash = load("frozen-binary-read-verification.json")
    require(rehash["native_executed"] is False and rehash["cargo_executed"] is False
        and rehash["binary_payload_copied"] is False and {row["name"] for row in rehash["records"]} == set(binaries)
        and len(rehash["records"]) == 2, "read-only frozen binary observation scope differs")
    for row in rehash["records"]:
        binary = binaries[row["name"]]
        require(row["binary_before"] == row["binary_after"] == {"sha256": binary["sha256"], "bytes": binary["bytes"]}
            and row["binary_before_after_raw_identical"] is True and row["source_before_after_raw_identical"] is True
            and row["source_snapshot_sha256"] == SOURCE_SHA and row["source_file_count"] == 682, "independent frozen binary raw read identity differs")
    for name, binary in binaries.items():
        raw = reader.read("frozen/" + name + "/source.json")
        require(sha256(raw).hexdigest() == SOURCE_SHA and len(json.loads(raw)) == 682, "frozen 682 source identity differs")
        require(binary["source_file_count"] == 682 and binary["source_snapshot_sha256"] == SOURCE_SHA
                and binary["build_exit_code"] == 0, "frozen source/build metadata differs")
        require(sha256(reader.read("helpers/check-native-view-windows.py")).hexdigest() == binary["win32_helper_sha256"], "frozen Win32 helper differs")
    rounds = {}
    exits = [[101], [101], [101], [0, 0, 101], [0, 0, 101], [0] * 6]
    for number, expected_exits in enumerate(exits, 1):
        folder = f"checks/round-{number:03d}"
        before, after = reader.read(folder + "/source-before.json"), reader.read(folder + "/source-after.json")
        require(before == after and sha256(before).hexdigest() == ROUND_SHAS[number - 1] and len(json.loads(before)) == 682, "per-round stable source differs")
        records = load(folder + "/checks.json")
        require([row["exit_code"] for row in records] == expected_exits and [row["name"] for row in records] == CHECK_NAMES[:len(expected_exits)], "retained round check/failure sequence differs")
        result = []
        for row in records:
            raw = reader.read(folder + "/" + row["name"] + ".txt")
            require(sha256(raw).hexdigest() == row["raw_sha256"] and row["source_unchanged"] is True, "raw check identity/source differs")
            result.append({"name": row["name"], "command": row["command"], "exit_code": row["exit_code"], "raw_tests": tests_from_raw(raw)})
        rounds[f"round-{number:03d}"] = {"source_file_count": 682, "source_snapshot_sha256": ROUND_SHAS[number - 1], "checks": result}
    for number, filename, marker in ((1, "type-check", b"missing-docs"), (2, "type-check", b"E0631"), (3, "type-check", b"E0631"), (4, "clippy", b"clippy::panic"), (5, "clippy", b"clippy::panic")):
        require(marker in reader.read(f"checks/round-{number:03d}/{filename}.txt"), "early raw failure omitted")
    suite = rounds["round-006"]["checks"][1]["raw_tests"]
    require(suite["passed"] == 535 and suite["failed"] == 0 and suite["ignored"] == 1
            and suite["test_result_count"] == suite["running_program_headers"] == 151, "final raw regression totals differ")
    outer_results = {}
    for name, folder in (("scoped-multi", "collection-001"), ("fluent-multi", "fluent-collection-101")):
        prefix = "outer/" + folder
        outer = load(prefix + "/result.json")
        binary = binaries[name]
        before, after = reader.read(prefix + "/source-before.json"), reader.read(prefix + "/source-after.json")
        require(before == after and sha256(before).hexdigest() == SOURCE_SHA and len(json.loads(before)) == 682, "outer stable 682 source differs")
        require(outer["exit_code"] == 0 and outer["source_unchanged"] is True and outer["source_file_count"] == 682
            and outer["source_snapshot_sha256"] == SOURCE_SHA and outer["binary_unchanged"] is True
            and outer["binary_before"] == outer["binary_after"] == {"sha256": binary["sha256"], "bytes": binary["bytes"]}, "outer source/binary metadata differs")
        for stream in ("stdout", "stderr"):
            require(sha256(reader.read(prefix + "/" + stream + ".raw")).hexdigest() == outer[stream + "_sha256"], "outer stream hash differs")
        helper = "helpers/" + ("scoped" if name == "scoped-multi" else "fluent") + "-collect-native.py"
        require(outer["collector_unchanged"] is True and sha256(reader.read(helper)).hexdigest() == outer["collector_sha256"], "outer execution-time collector digest differs")
        narrow(outer)
        outer_results[name] = {"exit_code": 0, "source_before_after_raw_identical": True, "binary_before_after_identity": outer["binary_before"], "collector_sha256": outer["collector_sha256"], "raw_stdout_sha256": outer["stdout_sha256"]}
    scoped, fluent = [], []
    for backend in ("gpu", "software"):
        folder = "native/scoped-multi/" + backend
        record = load(folder + "/result.json")
        raw = reader.read(folder + "/stdout.txt")
        parsed = scoped_stdout(raw, backend)
        require(record["backend_requested"] == backend and record["exit_code"] == record["cleanup_before_poll"] == 0
            and record["timed_out"] is False and record["collector_killed_process"] is False and record["errors"] == []
            and record["passed"] is True and record["parsed"] == parsed, "scoped collector result differs from raw")
        require(record["binary_sha256_before"] == record["binary_sha256_after"] == binaries["scoped-multi"]["sha256"]
            and record["source_snapshot_sha256_after"] == SOURCE_SHA and sha256(raw).hexdigest() == record["stdout_sha256"]
            and sha256(reader.read(folder + "/stderr.txt")).hexdigest() == record["stderr_sha256"], "scoped raw/binary identity differs")
        narrow(record)
        scoped.append({"backend": backend, "exit_code": 0, "mounted_labels": parsed["labels"], "fifo_created": {key: value["created"] for key, value in parsed["finals"].items()},
            "fifo_updated": {key: value["updated"] for key, value in parsed["finals"].items()}, "closed_weaks_raw_marker": True, **scoped_hwnds(record)})
        folder = "native/fluent-multi/" + backend
        record, raw = load(folder + "/result.json"), reader.read(folder + "/stdout.txt")
        parsed = fluent_stdout(raw, backend)
        require(record["backend_requested"] == backend and record["exit_code"] == 0 and record["timed_out"] is False
            and record["passed"] is True and record["binary_sha256"] == binaries["fluent-multi"]["sha256"]
            and record["mounted_label_sequences_from_stdout"] == parsed["mounted_labels"] and record["idle200_callback_counts_unchanged"] is True, "Fluent result differs from raw")
        narrow(record)
        fluent.append({"backend": backend, "exit_code": 0, **parsed, "closed_weaks_raw_marker": True, "idle_zero_present_claimed": False, **fluent_hwnds(record)})
    for name in ("scoped-multi", "fluent-multi"):
        summary = load("native/" + name + "/summary.json")
        require(summary["records"] == [load("native/" + name + "/" + backend + "/result.json") for backend in ("gpu", "software")]
                and summary["passed"] is True, "native summary differs from complete records")
        narrow(summary)
        if name == "scoped-multi":
            require(summary["collector_sha256"] == outer_results[name]["collector_sha256"], "scoped summary collector digest differs")
        else:
            require(summary["binary_sha256"] == binaries[name]["sha256"], "Fluent summary binary differs")
    scoped_outer = load("outer/collection-001/stdout.raw")
    require(scoped_outer == {"passed": True, "records": [{"backend": row["backend"], "exit": 0, "passed": True,
        "simultaneous": row["distinct_simultaneous_samples"], "remaining_second": row["first_destroyed_second_visible_samples"]} for row in scoped]}, "scoped outer raw report differs")
    fluent_outer = reader.read("outer/fluent-collection-101/stdout.raw").decode("utf-8")
    expected_lines = [f'{row["backend"]} exit= 0 simultaneous= {row["distinct_simultaneous_samples"]} second-only= {row["second_only_after_both_samples"]} passed= True' for row in fluent]
    require(fluent_outer.splitlines() == expected_lines, "Fluent outer raw report differs")
    scoped_code = reader.read("owned-lf/crates/apex-runtime/examples/scoped_multi_view.rs").decode()
    fluent_raw = reader.read("native-example-source/crates/apex-app/examples/fluent_multi_view.rs")
    frozen = load("frozen/fluent-multi/source.json")
    require(sha256(fluent_raw).hexdigest() == frozen["crates/apex-app/examples/fluent_multi_view.rs"], "Fluent example source differs from frozen binary input")
    for marker in ("first window weak/sender survived cleanup", "second window weak/sender survived cleanup", "window {id} retained by weak requester"):
        require(marker in scoped_code, "scoped weak closure source assertion absent")
    for marker in (b"closed first requester survived", b"closed second requester survived", b"window {id} weak requester kept it alive"):
        require(marker in fluent_raw, "Fluent weak closure source assertion absent")
    reference = load("original-proposals/channel/reference-source.json")
    require(reference["floem_version"] == "0.2.0" and reference["floem_commit"] == "574638db95a4cf898f6156fa1db375de7a1d49c3", "frozen Floem reference changed")
    return {"source_file_count": 682, "source_snapshot_sha256": SOURCE_SHA, "final_checks": 6,
        "regression_passed": 535, "regression_ignored": 1, "regression_failed": 0, "rounds": rounds,
        "retained_failed_attempts": 5, "native_scoped_multi": scoped, "native_shared_fluent": fluent,
        "outer_collections": outer_results, "independent_frozen_binary_raw_reads_verified": 2,
        "floem_reference_version": "0.2.0", "scoped_functional_stage_validated": True,
        "full_floem_verified": False, "full_ten_frameworks_verified": False, "complete_dimensions": "0/3",
        "performance_acceptance": False, "physical_scanout_verified": False, "pixel_reference_verified": False, "whole_goal_acceptance": False}


def verify(root, source="worktree", production_root=None):
    reader = Reader(root, source)
    production = Reader(production_root or root, source)
    raw_manifest = reader.read("artifact-manifest.json")
    require(sha256(raw_manifest).hexdigest() == MANIFEST_SHA, "fixed manifest hash differs")
    records = json.loads(raw_manifest)["files"]
    names = {safe(row["path"]) for row in records}
    require(len(names) == len(records) and reader.paths() == names | {"artifact-manifest.json"}, "artifact set differs")
    require(not any(Path(name).suffix.lower() in (".exe", ".dll", ".pdb") for name in names), "binary payload included")
    for row in records:
        raw = reader.read(row["path"])
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], "raw artifact differs: " + row["path"])
    for name, (count, digest) in ORIGINALS.items():
        original_manifest = reader.read("original-proposals/" + name + "/manifest.json")
        require(sha256(original_manifest).hexdigest() == digest, "original proposal manifest identity differs")
        original = json.loads(original_manifest)["artifacts"]
        require(len(original) == count, "original proposal denominator changed")
        require({path.removeprefix("original-proposals/" + name + "/") for path in names if path.startswith("original-proposals/" + name + "/")}
                == {row["path"] for row in original} | {"manifest.json"}, "original proposal complete file set differs")
        for row in original:
            raw = reader.read("original-proposals/" + name + "/" + row["path"])
            require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], "original raw proposal identity differs")
    for row in json.loads(reader.read("helper-identity.json"))["helpers"]:
        raw = reader.read("helpers/" + row["file"])
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], "captured helper identity differs")
    identity = json.loads(reader.read("owned-source-identity.json"))
    require(identity["owned_source_before_after_identical"] is True and [row["path"] for row in identity["owned_paths"]] == OWNED
            and identity["whole_worktree_identity"] is False, "owned capture scope differs")
    frozen = json.loads(reader.read("frozen/scoped-multi/source.json"))
    for row in identity["owned_paths"]:
        raw, lf = reader.read("owned-source/" + row["path"]), reader.read("owned-lf/" + row["path"])
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["raw_sha256"] == frozen[row["path"]]
                and len(lf) == row["lf_bytes"] and sha256(lf).hexdigest() == row["lf_sha256"] and raw.replace(b"\r\n", b"\n") == lf, "captured owned raw/LF differs")
        candidate = reader.read(row["proposal_archive_path"]).replace(b"\r\n", b"\n")
        require((candidate == lf) is row["matches_original_candidate_after_lf_normalization"], "proposal/final difference identity changed")
        if row["base"]:
            base = reader.read(row["base_archive_path"])
            require(len(base) == row["base"]["bytes"] and sha256(base).hexdigest() == row["base"]["raw_sha256"]
                    and sha256(base.replace(b"\r\n", b"\n")).hexdigest() == row["base"]["lf_sha256"], "owned base identity differs")
        require(sha256(production.project(row["path"]).replace(b"\r\n", b"\n")).hexdigest() == row["lf_sha256"], "current ten owned source LF differs: " + row["path"])
    require(final_patch(reader, identity["owned_paths"]) == reader.read("final-production.patch"), "final patch versus original base differs")
    result = derive(reader)
    require(result == json.loads(reader.read("test-summary.json")), "derived raw summary differs")
    return {"source": source, "artifact_count": len(records), "all_raw_artifacts_verified": True,
        "owned_source_lf_verified": 10, "original_proposal_artifacts_verified": 115, **result}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--source", choices=("worktree", "index", "head"), default="worktree")
    parser.add_argument("--production-root", type=Path, help="production root for target-only worktree candidate validation")
    args = parser.parse_args()
    print(json.dumps(verify(args.root, args.source, args.production_root), indent=2, ensure_ascii=False))
