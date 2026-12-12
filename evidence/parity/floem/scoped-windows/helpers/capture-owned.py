"""Capture only fixed scoped inputs into this target directory; never run native/Cargo."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE / "captured"
SOURCE_SHA = "b7316c3be0d02d5aba4def020a82d2415d9170dbb3b794174499277511421e3b"
ORIGINALS = {
    "channel": ("floem-scoped-channel-proposed", 63, "53879a73ec1e63eee5189d0e063496adada776a3c3f8b7761bcfbf4ae3125a7d"),
    "review": ("floem-scoped-review-proposed", 34, "1b7eca956f143f8432ef3637b4fb5e69d617697bb8e685fc6dfb704dffdb151c"),
    "native": ("floem-scoped-native-multi-proposed", 18, "9d48a6a7e7f8c38e6f453b1da8182f74709d4c62b36ec5eb2b8c2577b02b94c7"),
}
OWNED = [
    "crates/apex-reactive/src/cascade.rs", "crates/apex-reactive/src/reactive.rs",
    "crates/apex-reactive/tests/cascade_and_bridges.rs", "crates/apex-reactive/tests/scoped_signal.rs",
    "crates/apex-runtime/src/lib.rs", "crates/apex-runtime/src/view.rs", "crates/apex-runtime/src/ext_event.rs",
    "crates/apex-runtime/src/ext_event_tests.rs", "crates/apex-runtime/tests/scoped_channels.rs",
    "crates/apex-runtime/examples/scoped_multi_view.rs",
]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def put(name, raw):
    target = OUT / name
    require(not target.exists(), "capture must not overwrite: " + name)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(raw)


def copy(path, name):
    require(not path.is_symlink() and path.resolve().is_relative_to(ROOT), "source symlink/escape")
    put(name, path.read_bytes())


def json_put(name, value):
    put(name, (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode())


def copy_tree(path, name):
    for child in sorted(path.rglob("*")):
        require(not child.is_symlink() and child.resolve().is_relative_to(path.resolve()), "tree symlink/escape")
        if child.is_file():
            copy(child, name + "/" + child.relative_to(path).as_posix())


require(not OUT.exists(), "existing fixed capture must not be silently refreshed")
frozen_raw = (ROOT / "target/reference/floem-scoped-native-frozen-001/source.json").read_bytes()
require(sha256(frozen_raw).hexdigest() == SOURCE_SHA, "fixed source JSON identity")
frozen = json.loads(frozen_raw)
require(len(frozen) == 682, "source count changed")
before = {name: (ROOT / name).read_bytes() for name in OWNED}
require(all(sha256(raw).hexdigest() == frozen[name] for name, raw in before.items()), "owned raw differs from frozen source")
for name, (directory, count, digest) in ORIGINALS.items():
    directory = ROOT / "target/reference" / directory
    raw_manifest = (directory / "manifest.json").read_bytes()
    require(sha256(raw_manifest).hexdigest() == digest, "original manifest changed")
    records = json.loads(raw_manifest)["artifacts"]
    require(len(records) == count, "original artifact count changed")
    require({p.relative_to(directory).as_posix() for p in directory.rglob("*") if p.is_file()}
            == {row["path"] for row in records} | {"manifest.json"}, "original file set changed")
    for row in records:
        raw = (directory / row["path"]).read_bytes()
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], "original raw artifact changed")
        copy(directory / row["path"], "original-proposals/" + name + "/" + row["path"])
    put("original-proposals/" + name + "/manifest.json", raw_manifest)
for number in range(1, 7):
    name = f"round-{number:03d}"
    copy_tree(ROOT / "target/reference/floem-scoped-checks" / name, "checks/" + name)
for directory, name in (("floem-scoped-native-frozen-001", "scoped-multi"),
                        ("floem-scoped-fluent-frozen-001", "fluent-multi")):
    for filename in ("source.json", "binary.json"):
        copy(ROOT / "target/reference" / directory / filename, "frozen/" + name + "/" + filename)
records = []
for name, raw in before.items():
    lf = raw.replace(b"\r\n", b"\n")
    base_name = "original-proposals/channel/raw-base/" + name
    base = (OUT / base_name).read_bytes() if (OUT / base_name).is_file() else None
    proposed_name = "original-proposals/" + ("native" if name.endswith("/scoped_multi_view.rs") else "review") + "/candidate/" + name
    proposed = (OUT / proposed_name).read_bytes()
    put("owned-source/" + name, raw)
    put("owned-lf/" + name, lf)
    records.append({"path": name, "bytes": len(raw), "raw_sha256": sha256(raw).hexdigest(),
                    "lf_bytes": len(lf), "lf_sha256": sha256(lf).hexdigest(),
                    "matches_frozen_source_682": True, "proposal_archive_path": proposed_name,
                    "matches_original_candidate_after_lf_normalization": proposed.replace(b"\r\n", b"\n") == lf,
                    "base_archive_path": base_name if base is not None else None,
                    "base": None if base is None else {"bytes": len(base), "raw_sha256": sha256(base).hexdigest(),
                                                        "lf_sha256": sha256(base.replace(b"\r\n", b"\n")).hexdigest()}})
after = {name: (ROOT / name).read_bytes() for name in OWNED}
require(before == after, "owned source changed during capture")
head_command = ["git", "-c", "core.fsmonitor=false", "-C", str(ROOT), "rev-parse", "HEAD"]
head = subprocess.run(head_command, capture_output=True, check=False)
require(head.returncode == 0, "read-only HEAD identity failed")
json_put("owned-source-identity.json", {"observed_at_utc": datetime.now(timezone.utc).isoformat(),
    "head": head.stdout.decode().strip(), "head_command": head_command, "head_exit_code": head.returncode,
    "head_stdout_raw": head.stdout.decode(), "head_stderr_raw": head.stderr.decode(), "owned_paths": records,
    "owned_source_before_after_identical": True, "whole_worktree_identity": False,
    "snapshot_contract": "ten owned current raw paths captured without full source scan; raw matches fixed 682 JSON; LF normalization accepted for production storage"})
helpers = {
    "scoped-run-checks.py": ROOT / "target/reference/floem-scoped-checks/run-checks.py",
    "scoped-freeze-binary.py": ROOT / "target/reference/floem-scoped-native-multi-proposed/freeze-binary.py",
    "scoped-collect-native.py": ROOT / "target/reference/floem-scoped-native-multi-proposed/collect-native.py",
    "fluent-freeze-binary.py": ROOT / "target/reference/cpui-fluent-multi-view-proposed/freeze-binary.py",
    "fluent-collect-native.py": ROOT / "target/reference/cpui-fluent-multi-view-proposed/collect-native.py",
    "check-native-view-windows.py": ROOT / "scripts/check-native-view-windows.py",
    "capture-owned.py": HERE / "capture-owned.py",
}
helper_records = []
for name, path in helpers.items():
    raw = path.read_bytes()
    put("helpers/" + name, raw)
    helper_records.append({"file": name, "original_path": path.relative_to(ROOT).as_posix(),
                           "bytes": len(raw), "sha256": sha256(raw).hexdigest()})
json_put("helper-identity.json", {"helpers": helper_records,
    "capture_contract": "fixed helper bytes captured before archive seal; Win32 guard matches frozen binaries; scoped summary also records collector digest",
    "native_helpers_executed_by_child": False, "fluent_collector_execution_time_digest_recorded": False,
    "archive_helpers_are_not_executed_by_default_audit": True})
print(json.dumps({"captured_owned_paths": len(records), "original_artifacts": 115,
                  "source_snapshot_sha256": SOURCE_SHA, "production_written": False, "native_executed": False}))
