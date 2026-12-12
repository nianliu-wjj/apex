"""Read-only exact-membership verifier for this fixed Jalium candidate.

--write creates the initial manifest once and refuses to replace it. Full source,
bare Git and the 66MB upstream ZIP are cache inputs, separately verified by the
whole audit. No networking, source resampling or upstream execution occurs.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path

assert __debug__
OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
assert OUT == ROOT / "target/reference/jalium-inventory-proposed"
MANIFEST = OUT / "artifact-manifest.json"
EXCLUDED_CACHE_DIRECTORIES = {"repository-source", "official-git"}
EXCLUDED_ARCHIVE = "jalium-73d582762a99e6eec320739b0c79d530aeab16ff.zip"
SELF_CHECKS = {"checks/" + stem + suffix for stem in ("artifacts-first", "artifacts-default", "artifacts-final")
    for suffix in (".json", ".stdout.raw", ".stderr.raw")}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create an initial immutable manifest only; refuse if it exists")
parser.add_argument("--include-self-checks", action="store_true", help="also validate completed artifact verifier check records and their streams")
args = parser.parse_args()


def paths():
    result = []
    todo = [OUT]
    while todo:
        directory = todo.pop()
        with os.scandir(directory) as entries:
            for entry in entries:
                path = Path(entry.path)
                relative = path.relative_to(OUT).as_posix()
                assert not entry.is_symlink(), "symlink in fixed candidate: " + relative
                if directory == OUT and entry.name in EXCLUDED_CACHE_DIRECTORIES:
                    assert entry.is_dir(follow_symlinks=False)
                    continue
                if entry.is_dir(follow_symlinks=False):
                    todo.append(path)
                elif entry.is_file(follow_symlinks=False) and relative not in SELF_CHECKS | {MANIFEST.name, EXCLUDED_ARCHIVE}:
                    result.append(relative)
    return sorted(result)


if args.write:
    assert not MANIFEST.exists(), "never overwrite or refresh an artifact manifest"
    rows = [{"path": path, "bytes": len(raw), "sha256": sha256(raw).hexdigest()}
        for path in paths() for raw in [(OUT / path).read_bytes()]]
    record = {"repository": "VeryJokerJal/Jalium.UI", "version": "26.11.2",
        "commit": "73d582762a99e6eec320739b0c79d530aeab16ff", "scope": "immutable candidate evidence, excluding separately verified full cache inputs",
        "members": rows, "member_count": len(rows), "exact_membership_required": True,
        "excluded_cache_directories": sorted(EXCLUDED_CACHE_DIRECTORIES), "excluded_archive": EXCLUDED_ARCHIVE,
        "allowed_self_check_paths": sorted(SELF_CHECKS), "upstream_executed": False,
        "full_parity": "not_verified", "functional_denominator": "not_established"}
    MANIFEST.write_bytes((json.dumps(record, indent=2) + "\n").encode())
raw_manifest = MANIFEST.read_bytes()
record = json.loads(raw_manifest)
assert record["repository"] == "VeryJokerJal/Jalium.UI" and record["version"] == "26.11.2"
assert record["commit"] == "73d582762a99e6eec320739b0c79d530aeab16ff"
assert record["excluded_cache_directories"] == sorted(EXCLUDED_CACHE_DIRECTORIES)
assert record["excluded_archive"] == EXCLUDED_ARCHIVE and record["allowed_self_check_paths"] == sorted(SELF_CHECKS)
assert record["exact_membership_required"] and record["functional_denominator"] == "not_established"
members = record["members"]
assert len(members) == record["member_count"] and [row["path"] for row in members] == paths(), "candidate bytes or exact membership changed"
assert len({row["path"] for row in members}) == len(members)
locked = {row["path"]: row for row in members}
for row in members:
    path = (OUT / row["path"]).resolve()
    assert path.is_relative_to(OUT) and not path.is_symlink()
    raw = path.read_bytes()
    assert len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"], row["path"]
self_records = []
if args.include_self_checks:
    for stem in ("artifacts-first", "artifacts-default", "artifacts-final"):
        prefix = OUT / "checks" / stem
        path = Path(str(prefix) + ".json")
        if not path.exists():
            continue
        check = json.loads(path.read_bytes())
        assert check["exit_code"] == 0 and check["script"] == Path(__file__).name
        assert check["script_sha256"] == sha256(Path(__file__).read_bytes()).hexdigest()
        for stream in ("stdout", "stderr"):
            raw = Path(str(prefix) + "." + stream + ".raw").read_bytes()
            assert len(raw) == check[stream + "_bytes"] and sha256(raw).hexdigest() == check[stream + "_sha256"]
        self_records.append(stem)
print(json.dumps({"status": "candidate_artifact_identity_verified", "locked_members": len(members),
    "manifest_sha256": sha256(raw_manifest).hexdigest(), "self_check_records_verified": self_records,
    "full_repository_cache_reaudited_by_this_command": False, "functional_denominator": "not_established", "full_parity": "not_verified"}, indent=2))
