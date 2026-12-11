"""Verify exact immutable candidate bytes offline; --write creates the first lock.

ZIP/full source/bare Git are target caches checked by the whole auditor. Default
never refreshes a lock or silently incorporates new integration helper files.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path

assert __debug__, "do not disable validation"
OUT = Path(__file__).resolve().parent
LOCK = OUT / "artifact-lock.json"
EXCLUDED_DIRECTORIES = {"official-git", "repository-source", "__pycache__"}
SELF_LOGS = {"checks/artifacts-" + mode + suffix for mode in ("first", "default")
    for suffix in (".stdout.raw", ".stderr.raw", ".json")}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true")
parser.add_argument("--check-preparation", action="store_true")
args = parser.parse_args()
assert not (args.write and args.check_preparation)


def digest(path):
    raw = path.read_bytes()
    return {"bytes": len(raw), "sha256": sha256(raw).hexdigest()}


def read(relative):
    return json.loads((OUT / relative).read_bytes())


def members():
    result = {}
    for directory, names, files in os.walk(OUT, followlinks=False):
        names[:] = sorted(name for name in names if name not in EXCLUDED_DIRECTORIES)
        assert not any((Path(directory) / name).is_symlink() for name in names)
        for name in sorted(files):
            path = Path(directory) / name
            relative = path.relative_to(OUT).as_posix()
            if name.endswith((".zip", ".partial", ".pyc")) or relative == LOCK.name or relative in SELF_LOGS:
                continue
            assert not path.is_symlink()
            result[relative] = digest(path)
    return dict(sorted(result.items()))


inventory = read("inventory.json")
assert inventory["repository"] == "calvinhxx/Fluent-Qt" and inventory["version"] == "1.13.2"
assert inventory["commit"] == "33ab5725a2dfbf78f75971d55b6495f8491afd5c"
metadata = read("repository-metadata.json")
assert inventory["repository_file_count"] == metadata["repository_file_count"]
assert inventory["repository_source_bytes"] == metadata["repository_uncompressed_bytes"]
assert inventory["tree_object_count"] == metadata["git_tree_object_count"]
assert inventory["functional_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
for name, expected in inventory["artifact_identities"].items():
    assert digest(OUT / name) == expected, name
review = read("source-review.json")
assert review["fluent_qt_commit"] == inventory["commit"]
apex = {row["path"]: row for row in review["source_files"] if row["project"] == "apex"}
saved = {path.relative_to(OUT / "apex-source-snapshot").as_posix(): path
    for path in (OUT / "apex-source-snapshot").rglob("*") if path.is_file()}
assert set(saved) == set(apex)
for name, path in saved.items():
    assert digest(path) == {key: apex[name][key] for key in ("bytes", "sha256")}
gaps = read("gaps.json")
assert gaps["source_review_sha256"] == digest(OUT / "source-review.json")["sha256"]
assert sum(len(group["source_locations"]) for group in gaps["groups"]) == len(review["sites"])
contracts = read("official-declared-contracts.json")
assert contracts["source_count"] == len(contracts["sources"])
for source in contracts["sources"]:
    assert digest(OUT / source["archived_raw_path"]) == {key: source[key] for key in ("bytes", "sha256")}
expected_logs = {"acquisition-freeze": 0, "acquisition-tree": 0, "acquisition-archive": 0,
    "preparation": 0, "whole-first": 0, "whole-default": 0, "docs-first": 0, "docs-default": 0,
    "contracts-first": 0, "contracts-default": 0, "review-preparation": 1,
    "review-preparation-corrected": 0, "review-first": 0, "review-default": 0}
for stem, expected_exit in expected_logs.items():
    record = read("checks/" + stem + ".json")
    assert record["exit_code"] == expected_exit
    for stream in ("stdout", "stderr"):
        assert digest(OUT / ("checks/" + stem + "." + stream + ".raw")) == {
            "bytes": record[stream + "_bytes"], "sha256": record[stream + "_sha256"]}, (stem, stream)
    if expected_exit == 0:
        assert record["stderr_bytes"] == 0
failed = read("checks/review-preparation.json")
assert digest(OUT / "historical-scripts/prepare-review-first-failed.py")["sha256"] == failed["script_sha256"]
assert failed["stderr_bytes"] > 0
for mode in ("whole", "docs", "contracts", "review"):
    assert (OUT / ("checks/" + mode + "-first.stdout.raw")).read_bytes() == (OUT / ("checks/" + mode + "-default.stdout.raw")).read_bytes()
data = members()
assert {"README.md", "apex-map.md", "gaps.json", "inventory.json", "audit-fluent-qt.py",
    "audit-fluent-qt-docs.py", "audit-fluent-qt-contracts.py", "audit-fluent-qt-review.py", "audit-fluent-qt-artifacts.py"} <= set(data)
if not args.check_preparation:
    if args.write:
        assert not LOCK.exists(), "never refresh an immutable candidate artifact lock"
        record = {"scope": "exact immutable candidate artifact bytes excluding full ZIP/source/Git and explicit six self-log paths",
            "commit": inventory["commit"], "member_count": len(data), "members": data,
            "excluded_directories": sorted(EXCLUDED_DIRECTORIES), "excluded_self_logs": sorted(SELF_LOGS),
            "functional_denominator": "not_established", "full_parity": "not_verified"}
        LOCK.write_bytes((json.dumps(record, sort_keys=True, indent=2, ensure_ascii=False) + "\n").encode())
    raw = LOCK.read_bytes()
    record = json.loads(raw)
    assert raw == (json.dumps(record, sort_keys=True, indent=2, ensure_ascii=False) + "\n").encode()
    assert record["member_count"] == len(record["members"]) and record["members"] == data, "candidate artifact bytes or membership changed"
    assert record["excluded_directories"] == sorted(EXCLUDED_DIRECTORIES)
    assert record["excluded_self_logs"] == sorted(SELF_LOGS)
    for mode in ("first", "default"):
        prefix = OUT / ("checks/artifacts-" + mode)
        paths = [Path(str(prefix) + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
        if not any(path.exists() for path in paths):
            continue
        assert all(path.exists() for path in paths)
        logged = json.loads(paths[2].read_bytes())
        assert logged["exit_code"] == 0 and logged["script_sha256"] == digest(Path(__file__))["sha256"]
        for stream, path in zip(("stdout", "stderr"), paths):
            assert digest(path) == {"bytes": logged[stream + "_bytes"], "sha256": logged[stream + "_sha256"]}
        assert logged["stderr_bytes"] == 0
        printed = json.loads(paths[0].read_bytes())
        assert printed["lock_sha256"] == sha256(raw).hexdigest() and printed["member_count"] == len(data)
print(json.dumps({"status": "preparation_identity_logs_verified" if args.check_preparation else "exact_candidate_artifact_bytes_verified",
    "member_count": len(data), "source_review_file_count": len(review["source_files"]),
    "source_review_site_count": len(review["sites"]), "apex_snapshot_file_count": len(apex),
    "official_declared_contract_source_count": len(contracts["sources"]),
    "lock_sha256": None if args.check_preparation else sha256(raw).hexdigest(),
    "original_failed_runs_preserved": ["review-preparation"],
    "functional_denominator": "not_established", "full_parity": "not_verified"}, indent=2))
