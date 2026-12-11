"""Verify this candidate's exact immutable artifact members offline by raw bytes.

Default mode never writes. --write creates the first lock only after semantic
identity/log prechecks. ZIP, full inert source and bare Git cache stay in target
and are checked by the whole audit, not copied into a later evidence archive.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path

assert __debug__
OUT = Path(__file__).resolve().parent
LOCK = OUT / "artifact-lock.json"
EXCLUDED_DIRECTORIES = {"official-git", "repository-source", "__pycache__"}
SELF_LOGS = {"checks/artifacts-" + mode + suffix for mode in ("initial-write", "read-only")
    for suffix in (".stdout.raw", ".stderr.raw", ".json")}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first lock; never refresh")
parser.add_argument("--check-preparation", action="store_true", help="read-only identity/log prechecks without requiring a lock")
args = parser.parse_args()
assert not (args.write and args.check_preparation)

def digest(path):
    data = path.read_bytes()
    return {"bytes": len(data), "sha256": sha256(data).hexdigest()}

def members():
    result = {}
    for root, directories, files in os.walk(OUT, followlinks=False):
        directories[:] = sorted(name for name in directories if name not in EXCLUDED_DIRECTORIES)
        assert not any((Path(root) / name).is_symlink() for name in directories)
        for name in sorted(files):
            path = Path(root) / name
            relative = path.relative_to(OUT).as_posix()
            if name.endswith((".zip", ".partial", ".pyc")) or relative == LOCK.name or relative in SELF_LOGS:
                continue
            assert not path.is_symlink(), relative
            result[relative] = digest(path)
    return dict(sorted(result.items()))

def json_read(relative):
    return json.loads((OUT / relative).read_bytes())

inventory = json_read("inventory.json")
assert inventory["repository"] == "egoist/mygo" and inventory["version"] == "0.11.1"
assert inventory["commit"] == "a6b1443931c10e6308c5fec726ec9544ee54bba5"
assert inventory["file_count"] == 3308 and inventory["tree_object_count"] == 379
assert inventory["source_bytes"] == 37132880 and inventory["go_file_count"] == 2452
assert inventory["ts_tsx_suffix_file_count"] == 125 and inventory["typescript_tsx_source_file_count"] == 118
assert inventory["mpeg_transport_stream_fixture_count"] == 7
assert inventory["function_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
for relative, key in (("source-manifest.sha256", "manifest_sha256"), ("repository-git-blobs.tsv", "git_blobs_tsv_sha256"),
    ("public-api-candidates.tsv", "candidate_sha256"), ("features-and-targets.json", "metadata_sha256")):
    assert digest(OUT / relative)["sha256"] == inventory[key], relative
docs = json_read("documentation-contract-index.json")
assert docs["page_counts_by_root"] == {"docs": 127, "docs-zh": 126} and docs["page_count"] == len(docs["pages"]) == 253
review = json_read("source-review.json")
assert review["mygo_commit"] == inventory["commit"] and review["full_parity"] == "not_verified"
apex_files = {row["path"]: row for row in review["source_files"] if row["project"] == "apex"}
snapshot_files = {path.relative_to(OUT / "apex-source-snapshot").as_posix(): path
    for path in (OUT / "apex-source-snapshot").rglob("*") if path.is_file()}
assert set(snapshot_files) == set(apex_files)
for relative, path in snapshot_files.items():
    assert digest(path) == {key: apex_files[relative][key] for key in ("bytes", "sha256")}, relative
gaps = json_read("gaps.json")
assert len(gaps["groups"]) == 8 and sum(len(row["source_locations"]) for row in gaps["groups"]) == len(review["sites"])
assert gaps["source_review_sha256"] == digest(OUT / "source-review.json")["sha256"]
assert gaps["documentation_contract_index_sha256"] == digest(OUT / "documentation-contract-index.json")["sha256"]
expected_logs = {"acquisition-freeze": 0, "acquisition-tree": 0, "acquisition-archive": 0,
    "whole-initial-write": 1, "whole-media-corrected-write": 0, "whole-read-only": 0,
    "documentation-initial-write": 0, "documentation-read-only": 0,
    "source-review-initial-write": 0, "source-review-read-only": 0}
for stem, expected_exit in expected_logs.items():
    record = json_read("checks/" + stem + ".json")
    assert record["exit_code"] == expected_exit, stem
    for stream in ("stdout", "stderr"):
        assert digest(OUT / record[stream + "_path"]) == {"bytes": record[stream + "_bytes"], "sha256": record[stream + "_sha256"]}, stem
    if expected_exit == 0:
        assert record["stderr_bytes"] == 0, stem
failure = json_read("checks/whole-initial-write.json")
assert digest(OUT / "checks/whole-initial-write-script.py.raw")["sha256"] == failure["script_sha256"]
assert json_read("checks/preparation-remaindering-rea.json")["exit_code"] == 1
assert json_read("checks/preparation-dependent-missing-script.json")["exit_code"] == 2
assert digest(OUT / "checks/preparation-remaindering-rea-script.py.raw")["sha256"] == json_read("checks/preparation-remaindering-rea.json")["script_sha256"]
assert (OUT / "checks/preparation-remaindering-rea.stderr.raw").read_bytes()
assert (OUT / "checks/preparation-dependent-missing-script.stderr.raw").read_bytes()
assert (OUT / "checks/whole-media-corrected-write.stdout.raw").read_bytes() == (OUT / "checks/whole-read-only.stdout.raw").read_bytes()
assert (OUT / "checks/source-review-initial-write.stdout.raw").read_bytes() == (OUT / "checks/source-review-read-only.stdout.raw").read_bytes()
assert (OUT / "checks/documentation-initial-write.stdout.raw").read_bytes() == (OUT / "checks/documentation-read-only.stdout.raw").read_bytes()
data = members()
assert {"audit-mygo.py", "audit-mygo-docs.py", "audit-mygo-review.py", "audit-mygo-artifacts.py", "README.md", "apex-map.md"} <= set(data)
if not args.check_preparation:
    if args.write:
        assert not LOCK.exists(), "never overwrite/refresh an immutable artifact lock"
        record = {"scope": "exact candidate artifact bytes excluding ZIP/source/Git and explicit artifact self-log paths",
            "commit": inventory["commit"], "member_count": len(data), "members": data,
            "excluded_directories": sorted(EXCLUDED_DIRECTORIES), "excluded_self_logs": sorted(SELF_LOGS),
            "function_denominator": "not_established", "full_parity": "not_verified"}
        raw = (json.dumps(record, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()
        LOCK.write_bytes(raw)
    raw = LOCK.read_bytes()
    record = json.loads(raw)
    assert raw == (json.dumps(record, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode(), "lock canonical bytes changed"
    assert record["member_count"] == len(record["members"])
    assert record["members"] == data, "candidate artifact bytes or membership changed"
    assert record["excluded_directories"] == sorted(EXCLUDED_DIRECTORIES) and record["excluded_self_logs"] == sorted(SELF_LOGS)
    for mode in ("initial-write", "read-only"):
        stem = OUT / ("checks/artifacts-" + mode)
        paths = [Path(str(stem) + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
        if not any(path.exists() for path in paths):
            continue
        assert all(path.exists() for path in paths), "partial artifact self-log set"
        check = json.loads(paths[2].read_bytes())
        assert check["exit_code"] == 0 and check["script_sha256"] == digest(Path(__file__))["sha256"]
        for stream, path in zip(("stdout", "stderr"), paths):
            assert digest(path) == {"bytes": check[stream + "_bytes"], "sha256": check[stream + "_sha256"]}
        assert check["stderr_bytes"] == 0
        printed = json.loads(paths[0].read_bytes())
        assert printed["lock_sha256"] == sha256(raw).hexdigest() and printed["member_count"] == len(data)
print(json.dumps({"status": "preparation_identity_logs_verified" if args.check_preparation else "exact_candidate_artifact_bytes_verified",
    "member_count": len(data), "source_review_file_count": len(review["source_files"]), "source_review_site_count": len(review["sites"]),
    "apex_snapshot_file_count": len(apex_files), "documentation_page_count": len(docs["pages"]),
    "lock_sha256": None if args.check_preparation else sha256(raw).hexdigest(),
    "original_failed_runs_preserved": ["preparation-remaindering-rea", "preparation-dependent-missing-script", "whole-initial-write"],
    "full_parity": "not_verified"}, indent=2))
