"""Verify immutable Viva evidence and actual logs; optional Git modes read stored blobs offline.

Default mode is read-only. --write creates one missing formal manifest, never
refreshes it. --git-index/--git-head inspect actual Git bytes and membership;
they do not stage, checkout, run upstream code, build, or contact the network.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess

assert __debug__, "do not disable validation with -O"
ROOT = Path(__file__).resolve().parents[1]
OUT = "evidence/parity/viva"
ORIGINAL = OUT + "/original-candidate"
assert Path(__file__).resolve() == ROOT / "scripts/audit-viva-artifacts.py"
ORIGINAL_LOCK_SHA256 = "6d2acca2c4f7e340340a6fa74d93c41c04608713b8e003663914da32341e0f2a"
REVIEW_SHA256 = "23b9e25f6523dcdffd580b88f2ab28e16e8c82c2138444caeeffa87135b09004"
COMMIT = "92ab4d138411f2c306450e58c820b96bfad12473"
SCRIPTS = ("scripts/audit-viva.py", "scripts/audit-viva-review.py", "scripts/audit-viva-artifacts.py")
SELF_RECORDS = {OUT + "/checks/artifact-verification.stdout.raw", OUT + "/checks/artifact-verification.stderr.raw", OUT + "/checks/artifact-verification.json"}
LOCK = OUT + "/artifact-lock.sha256"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create one missing immutable working-tree manifest")
git_mode = parser.add_mutually_exclusive_group()
git_mode.add_argument("--git-index", action="store_true", help="read actual stage-0 index blobs and manifest")
git_mode.add_argument("--git-head", action="store_true", help="read actual HEAD tree blobs and manifest")
args = parser.parse_args()
assert not (args.write and (args.git_index or args.git_head)), "Git modes are read-only"
mode = "git_index" if args.git_index else "git_head" if args.git_head else "working_tree"


def safe(relative):
    assert relative and not relative.startswith("/") and "\\" not in relative
    assert all(part not in ("", ".", "..") for part in relative.split("/")), relative
    path = (ROOT / relative).resolve()
    assert path.is_relative_to(ROOT) and not path.is_symlink(), relative
    return relative


def git(arguments):
    environment = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "GIT_NO_LAZY_FETCH": "1"}
    result = subprocess.run(["git", "-c", "core.hooksPath=NUL", "-c", "maintenance.auto=false", *arguments],
        cwd=ROOT, env=environment, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=90)
    assert result.returncode == 0, f"read-only Git command failed: {arguments}: {result.stderr.decode(errors='replace')}"
    return result.stdout


objects = {}
if mode == "git_index":
    listing = git(["ls-files", "--stage", "-z", "--", OUT, *SCRIPTS])
    for row in listing.split(b"\0"):
        if not row:
            continue
        header, raw_path = row.split(b"\t", 1)
        file_mode, object_id, stage = header.decode().split()
        relative = safe(raw_path.decode())
        assert stage == "0" and file_mode in ("100644", "100755"), (relative, file_mode, stage)
        assert relative not in objects
        objects[relative] = object_id
elif mode == "git_head":
    listing = git(["ls-tree", "-r", "-z", "HEAD", "--", OUT, *SCRIPTS])
    for row in listing.split(b"\0"):
        if not row:
            continue
        header, raw_path = row.split(b"\t", 1)
        file_mode, kind, object_id = header.decode().split()
        relative = safe(raw_path.decode())
        assert kind == "blob" and file_mode in ("100644", "100755"), (relative, file_mode, kind)
        assert relative not in objects
        objects[relative] = object_id
else:
    directory = ROOT / OUT
    assert directory.is_dir() and not directory.is_symlink()
    for path in directory.rglob("*"):
        assert not path.is_symlink() and path.resolve().is_relative_to(directory), path
        if path.is_file():
            objects[safe(path.relative_to(ROOT).as_posix())] = None
    for relative in SCRIPTS:
        assert (ROOT / relative).is_file()
        objects[relative] = None
cache = {}


def read(relative):
    safe(relative)
    assert relative in objects, f"missing {mode} stored evidence member: {relative}"
    if relative not in cache:
        cache[relative] = (ROOT / relative).read_bytes() if mode == "working_tree" else git(["cat-file", "blob", objects[relative]])
    return cache[relative]


def parse_lock(raw):
    result = {}
    for line in raw.decode().splitlines():
        digest, relative = line.split("  ", 1)
        safe(relative)
        assert re.fullmatch(r"[0-9a-f]{64}", digest) and relative not in result
        result[relative] = digest
    return result


original_lock = read(ORIGINAL + "/artifact-lock.sha256")
assert sha256(original_lock).hexdigest() == ORIGINAL_LOCK_SHA256
original = parse_lock(original_lock)
assert len(original) == 50
for relative, digest in original.items():
    assert sha256(read(ORIGINAL + "/" + relative)).hexdigest() == digest, f"original bytes changed: {relative}"
original_extras = {"artifact-lock.sha256", "checks/artifact-verification.stdout.raw", "checks/artifact-verification.stderr.raw", "checks/artifact-verification.json"}
original_actual = {relative.removeprefix(ORIGINAL + "/") for relative in objects if relative.startswith(ORIGINAL + "/")}
assert original_actual == set(original) | original_extras, "original candidate membership changed"
review_raw = read(OUT + "/source-review.json")
assert sha256(review_raw).hexdigest() == REVIEW_SHA256 and review_raw == read(ORIGINAL + "/source-review.json")
review = json.loads(review_raw)
assert review["viva_commit"] == COMMIT and review["apex_source_is_dirty_snapshot"] is True
assert review["apex_git_head"] == "4d8c629bdb70c1437ae644d5b4896e6f781dc01f"
assert len(review["source_files"]) == 29 and len(review["sites"]) == 43
apex_snapshots = 0
for entry in review["source_files"]:
    if entry["project"] == "apex":
        relative = "apex-source-snapshot/" + entry["path"]
        raw = read(OUT + "/" + relative)
        assert raw == read(ORIGINAL + "/" + relative) and sha256(raw).hexdigest() == entry["sha256"]
        apex_snapshots += 1
assert apex_snapshots == 14
inventory = json.loads(read(OUT + "/inventory.json"))
assert inventory["commit"] == COMMIT and inventory["file_count"] == 3320 and inventory["tree_object_count"] == 277
assert inventory["candidate_sha256"] == "9f43c70b1216acc07d0deddd9113d62f9275b30fd4b97e97b6979cf791e751da"
assert inventory["function_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
for name in ("source-manifest.sha256", "repository-git-blobs.tsv", "public-api-candidates.tsv", "features-and-targets.json", "inventory.json",
    "frozen-version-identity.json", "frozen-release.raw.json", "frozen-git-refs.raw.txt", "archive-receipt.json", "rest-commit-attempt.json",
    "rest-commit-response.raw", "repository-tree-identity.json", "official-commit.raw", "official-root-tree.raw", "official-ls-tree.raw",
    "official-git-trees.batch", "official-full-tree.json", "gaps.md", "apex-map.md"):
    assert read(OUT + "/" + name) == read(ORIGINAL + "/" + name), f"formal canonical identity changed: {name}"


def verify_streams(record, prefix, paths_key="path"):
    assert record["exit_code"] == 0
    for stream in ("stdout", "stderr"):
        raw = read(prefix + "/" + record[stream + "_" + paths_key])
        assert sha256(raw).hexdigest() == record[stream + "_sha256"]
        if stream + "_bytes" in record:
            assert len(raw) == record[stream + "_bytes"]
        if stream == "stderr":
            assert not raw


original_verification = json.loads(read(ORIGINAL + "/checks/verification.json"))
assert [entry["script"] for entry in original_verification["checks"]] == ["audit-viva.py", "audit-viva-review.py"]
for entry in original_verification["checks"]:
    raw = read(ORIGINAL + "/" + entry["script"])
    assert len(raw) == entry["script_bytes"] and sha256(raw).hexdigest() == entry["script_sha256"]
    verify_streams(entry, ORIGINAL)
original_artifact = json.loads(read(ORIGINAL + "/checks/artifact-verification.json"))
assert original_artifact["script_sha256"] == sha256(read(ORIGINAL + "/audit-viva-artifacts.py")).hexdigest()
verify_streams(original_artifact, ORIGINAL)
original_check = json.loads(read(OUT + "/checks/original-candidate-verification.json"))
assert original_check["original_lock_sha256"] == ORIGINAL_LOCK_SHA256 and original_check["original_candidate_modified"] is False
assert original_check["script_sha256"] == sha256(read(ORIGINAL + "/audit-viva-artifacts.py")).hexdigest()
verify_streams(original_check, OUT, "file")
integration = json.loads(read(OUT + "/checks/integrated-verification.json"))
assert [entry["script"] for entry in integration["commands"]] == list(SCRIPTS[:2])
for entry in integration["commands"]:
    assert sha256(read(entry["script"])).hexdigest() == entry["script_sha256"]
    verify_streams(entry, OUT, "file")
    original_name = entry["script"].removeprefix("scripts/")
    old = next(item for item in original_verification["checks"] if item["script"] == original_name)
    assert read(OUT + "/" + entry["stdout_file"]) == read(ORIGINAL + "/" + old["stdout_path"]), "formal stdout differs from original candidate"
for relative, digest in integration["formal_scripts"].items():
    assert relative in SCRIPTS and sha256(read(relative)).hexdigest() == digest
assert set(integration["formal_scripts"]) == set(SCRIPTS)
formal_members = {relative for relative in objects if relative != LOCK and relative not in SELF_RECORDS}
assert all(not relative.endswith(".zip") and "/repository-source/" not in relative and "/official-git/" not in relative for relative in formal_members)
computed = "".join(f"{sha256(read(relative)).hexdigest()}  {relative}\n" for relative in sorted(formal_members)).encode()
if args.write and LOCK not in objects:
    (ROOT / LOCK).write_bytes(computed)
    objects[LOCK] = None
assert read(LOCK) == computed, f"formal {mode} manifest bytes or membership changed"
summary = {"status": "original_and_formal_stored_artifact_bytes_actual_logs_and_manifest_verified_not_parity",
    "read_mode": mode, "original_locked_artifact_count": 50, "original_extra_record_count": 4,
    "original_lock_sha256": ORIGINAL_LOCK_SHA256, "formal_artifact_count": len(formal_members),
    "formal_lock_sha256": sha256(computed).hexdigest(), "source_review_sha256": REVIEW_SHA256,
    "original_whole_review_exit_codes": [entry["exit_code"] for entry in original_verification["checks"]],
    "formal_whole_review_exit_codes": [entry["exit_code"] for entry in integration["commands"]],
    "immutable_apex_raw_snapshot_count": apex_snapshots, "git_manifest_itself_read": mode != "working_tree",
    "function_denominator": "not_established", "full_parity": "not_verified"}
if SELF_RECORDS <= set(objects):
    final = json.loads(read(OUT + "/checks/artifact-verification.json"))
    assert final["script_sha256"] == sha256(read(SCRIPTS[2])).hexdigest()
    verify_streams(final, OUT)
    saved_summary = json.loads(read(OUT + "/" + final["stdout_path"]))
    assert saved_summary["formal_lock_sha256"] == summary["formal_lock_sha256"]
    assert saved_summary["formal_artifact_count"] == summary["formal_artifact_count"] and saved_summary["full_parity"] == "not_verified"
else:
    assert not (SELF_RECORDS & set(objects)), "partially preserved final artifact record/logs"
print(json.dumps(summary, indent=2))
