"""Verify fixed Jalium source/record identities in the worktree or actual Git blobs.

--write creates a missing immutable formal manifest once; all other modes are
read-only. This does not infer runtime, complete API parity or current-source
success from a historical snapshot. Run audit-jalium.py for full cached ZIP and
source verification. No networking or upstream execution takes place.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess

assert __debug__
ROOT = Path(__file__).resolve().parents[1]
OUT = "evidence/parity/jalium"
ORIGINAL = OUT + "/original-candidate"
LOCK = OUT + "/artifact-lock.sha256"
OLD_SHA = "c9f6257c1653872dba75e15e3997c50e91f1251a8c1a25ff69cea9e50b50d676"
REVIEW_SHA = "6f91b99dfd2dba92d1cdb8a1fd932374ab092305bad490f17a6cc6ca1ab80a1a"
SCRIPTS = tuple("scripts/audit-jalium" + suffix + ".py"
    for suffix in ("", "-package", "-contracts", "-review", "-artifacts"))
SELF = {OUT + "/checks/artifact-verification" + suffix
    for suffix in (".json", ".stdout.raw", ".stderr.raw")}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create one missing formal manifest; never refresh")
choice = parser.add_mutually_exclusive_group()
choice.add_argument("--git-index", action="store_true", help="read actual stage-0 index blobs and membership")
choice.add_argument("--git-head", action="store_true", help="read actual HEAD tree blobs and membership")
args = parser.parse_args()
assert not (args.write and (args.git_index or args.git_head))
mode = "git_index" if args.git_index else "git_head" if args.git_head else "working_tree"
if mode != "working_tree":
    assert (ROOT / "Cargo.toml").is_file() and (ROOT / ".git").exists(), "Git modes require installed actual repository scripts"


def safe(relative):
    assert relative and not relative.startswith("/") and "\\" not in relative
    assert all(part not in ("", ".", "..") for part in relative.split("/")), relative
    path = (ROOT / relative).resolve()
    assert path.is_relative_to(ROOT) and not path.is_symlink(), relative
    return relative


def git(arguments):
    environment = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "GIT_NO_LAZY_FETCH": "1"}
    result = subprocess.run(["git", "-c", "core.hooksPath=NUL", "-c", "maintenance.auto=false",
        "-c", "core.fsmonitor=false", *arguments], cwd=ROOT, env=environment,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=90)
    assert result.returncode == 0, (arguments, result.stderr.decode(errors="replace"))
    return result.stdout


objects = {}
if mode == "working_tree":
    directory = ROOT / OUT
    assert directory.is_dir() and not directory.is_symlink()
    for path in directory.rglob("*"):
        assert not path.is_symlink() and path.resolve().is_relative_to(directory), path
        if path.is_file():
            objects[safe(path.relative_to(ROOT).as_posix())] = None
    for name in SCRIPTS:
        assert (ROOT / name).is_file() and not (ROOT / name).is_symlink()
        objects[name] = None
else:
    listing = git(["ls-files", "--stage", "-z", "--", OUT, *SCRIPTS]) if mode == "git_index" else git(
        ["ls-tree", "-r", "-z", "HEAD", "--", OUT, *SCRIPTS])
    for entry in listing.split(b"\0"):
        if not entry:
            continue
        header, name = entry.split(b"\t", 1)
        fields = header.decode().split()
        assert len(fields) == 3 and fields[0] in ("100644", "100755")
        assert fields[2] == "0" if mode == "git_index" else fields[1] == "blob"
        relative = safe(name.decode())
        assert relative.startswith(OUT + "/") or relative in SCRIPTS
        assert relative not in objects
        objects[relative] = fields[1] if mode == "git_index" else fields[2]
cache = {}


def read(relative):
    safe(relative)
    assert relative in objects, "missing actual " + mode + " member: " + relative
    if relative not in cache:
        cache[relative] = (ROOT / relative).read_bytes() if mode == "working_tree" else git(["cat-file", "blob", objects[relative]])
    return cache[relative]


def identity(raw):
    return {"bytes": len(raw), "sha256": sha256(raw).hexdigest()}


def load(relative):
    return json.loads(read(relative))


def streams(record, prefix, stem, expected_exit):
    assert record["exit_code"] == expected_exit, (stem, record["exit_code"])
    for stream in ("stdout", "stderr"):
        relative = record.get(stream + "_file", stem + "." + stream + ".raw")
        raw = read(prefix + "/" + relative)
        assert identity(raw) == {"bytes": record[stream + "_bytes"], "sha256": record[stream + "_sha256"]}, (stem, stream)
    return record


old_raw = read(ORIGINAL + "/artifact-manifest.json")
assert sha256(old_raw).hexdigest() == OLD_SHA
old = json.loads(old_raw)
assert old["member_count"] == len(old["members"]) == 220 and old["exact_membership_required"]
assert old["functional_denominator"] == "not_established" and old["full_parity"] == "not_verified"
assert old["commit"] == "73d582762a99e6eec320739b0c79d530aeab16ff"
assert len({row["path"] for row in old["members"]}) == 220
old_members = {row["path"] for row in old["members"]}
for row in old["members"]:
    assert identity(read(ORIGINAL + "/" + safe(row["path"]))) == {key: row[key] for key in ("bytes", "sha256")}, row["path"]
original_objects = {name.removeprefix(ORIGINAL + "/") for name in objects if name.startswith(ORIGINAL + "/")}
assert len(old["allowed_self_check_paths"]) == 9
assert original_objects == old_members | {"artifact-manifest.json", *old["allowed_self_check_paths"]}
assert len(original_objects) == 230
script_hashes = {sha256(read(ORIGINAL + "/" + row["path"])).hexdigest()
    for row in old["members"] if row["path"].endswith(".py")}
expected_checks = {"artifacts-default": 0, "artifacts-final": 0, "artifacts-first": 0,
    "contracts-default": 0, "contracts-first": 0, "navigation-fixtures": 0,
    "navigation-optimization": 0, "notice-capture": 0, "nuget-corrected": 0, "nuget-first": 1,
    "package-default": 0, "package-first": 0, "records-finalize": 0, "review-capture": 0,
    "review-default": 0, "whole-corrected": 0, "whole-default": 0, "whole-first": 4294967295}
for stem, code in expected_checks.items():
    record = streams(load(ORIGINAL + "/checks/" + stem + ".json"), ORIGINAL + "/checks", stem, code)
    assert record["script_sha256"] in script_hashes, stem
    if stem.startswith("artifacts-"):
        output = load(ORIGINAL + "/checks/" + stem + ".stdout.raw")
        assert output["manifest_sha256"] == OLD_SHA and output["locked_members"] == 220
assert b"UnicodeDecodeError" in read(ORIGINAL + "/checks/nuget-first.stderr.raw")
first = load(ORIGINAL + "/checks/whole-first.json")
assert first["stdout_bytes"] == first["stderr_bytes"] == 0
for initial, default in (("whole-corrected", "whole-default"), ("package-first", "package-default"), ("contracts-first", "contracts-default")):
    for stream in ("stdout", "stderr"):
        assert read(ORIGINAL + "/checks/" + initial + "." + stream + ".raw") == read(ORIGINAL + "/checks/" + default + "." + stream + ".raw")
inventory = load(ORIGINAL + "/inventory.json")
assert inventory["full_repository_file_count"] == 5491 and inventory["all_git_tree_objects"] == 348
assert inventory["supplemental_vendor_count"] == 120 and inventory["original_whole_vendor_path_tag_count"] == 2
assert inventory["full_parity"] == "not_verified" and inventory["public_api_reachability_and_functional_denominator"] == "not_established"
assert inventory["nuget_package_bytes"] == 30960 and inventory["nuget_metapackage_not_entire_repository_or_all_dependency_binaries"]
for name, expected in inventory["identities"].items():
    assert identity(read(ORIGINAL + "/" + name)) == expected, name
original_check = streams(load(OUT + "/checks/original-candidate-verification.json"), OUT, "original-candidate-verification", 0)
assert original_check["original_manifest_sha256"] == OLD_SHA and original_check["original_locked_members"] == 220
assert original_check["original_preserved_files"] == 230 and original_check["original_candidate_modified"] is False
assert original_check["script_sha256"] == sha256(read(ORIGINAL + "/audit-jalium-artifacts.py")).hexdigest()
revisions = load(OUT + "/source-review-revisions.json")
assert revisions["original_source_review_sha256"] == REVIEW_SHA and revisions["new_source_review_revision"] == 2
assert revisions["full_parity"] == "not_verified" and revisions["functional_denominator"] == "not_established"
for prefix, expected_sha, revision in ((ORIGINAL, REVIEW_SHA, 1), (OUT + "/current-review", revisions["new_source_review_sha256"], 2)):
    review_raw = read(prefix + "/source-review.json")
    assert sha256(review_raw).hexdigest() == expected_sha
    review = json.loads(review_raw)
    assert len(review["source_files"]) == 34 and len(review["sites"]) == 44
    assert len(review["selected_behavior_groups"]) == 8
    assert review["full_parity"] == "not_verified" and review["functional_denominator"] == "not_established"
    if revision == 2:
        assert review["source_review_revision"] == 2 and review["previous_source_review_sha256"] == REVIEW_SHA
        assert review["new_snapshot_does_not_refresh_original_evidence"]
    contents = {}
    for row in review["source_files"]:
        folder = "official-review-source" if row["project"] == "jalium" else "apex-source-snapshot"
        raw = read(prefix + "/" + folder + "/" + row["path"])
        assert identity(raw) == {key: row[key] for key in ("bytes", "sha256")}
        assert sha256(raw.replace(b"\r\n", b"\n")).hexdigest() == row["canonical_lf_sha256"]
        contents[row["project"], row["path"]] = raw
    for site in review["sites"]:
        lines = contents[site["project"], site["path"]].replace(b"\r\n", b"\n").decode("utf-8-sig").splitlines(keepends=True)
        matches = [n for n, line in enumerate(lines, 1) if site["anchor"] in line]
        assert matches == site["anchor_matching_lines"] and site["anchor_line"] == matches[site["selected_occurrence"]]
        excerpt = ''.join(lines[site["start_line"] - 1:site["end_line"]])
        assert excerpt == site["excerpt"] and sha256(excerpt.encode()).hexdigest() == site["excerpt_canonical_lf_sha256"]
    assert all(group["acceptance_status"] == "not_verified" and not group["is_full_feature_denominator"] for group in review["selected_behavior_groups"])
post = OUT + "/post-freeze-review"
streams(load(post + "/current-default.json"), post, "current-default", 1)
streams(load(post + "/historical-snapshot-only.json"), post, "historical-snapshot-only", 0)
assert b"semantic review stale" in read(post + "/current-default.stderr.raw")
assert load(post + "/historical-snapshot-only.stdout.raw")["current_source_verified"] is False
note = load(post + "/invalidation.json")
assert note["original_candidate_manifest_sha256"] == OLD_SHA and note["original_source_review_sha256"] == REVIEW_SHA
assert note["current_worktree_not_certified_by_historical_snapshot"]
capture = streams(load(OUT + "/checks/new-source-capture.json"), OUT + "/checks", "new-source-capture", 0)
assert capture["script_sha256"] == sha256(read(OUT + "/historical-scripts/capture-current.py")).hexdigest()
for stem, code, suffix in (("package", 0, "-package"), ("contracts", 0, "-contracts"),
    ("historical-current", 1, "-review"), ("historical-snapshot-only", 0, "-review"), ("new-current", 0, "-review")):
    record = streams(load(OUT + "/checks/" + stem + ".json"), OUT + "/checks", stem, code)
    assert record["script_sha256"] == sha256(read("scripts/audit-jalium" + suffix + ".py")).hexdigest()
    if stem in ("package", "contracts"):
        assert read(OUT + "/checks/" + stem + ".stdout.raw") == read(ORIGINAL + "/checks/" + stem + "-default.stdout.raw")
    if stem == "historical-current":
        assert b"semantic review stale" in read(OUT + "/checks/" + stem + ".stderr.raw")
    if stem == "historical-snapshot-only":
        assert load(OUT + "/checks/" + stem + ".stdout.raw")["current_source_verified"] is False
    if stem == "new-current":
        printed = load(OUT + "/checks/" + stem + ".stdout.raw")
        assert printed["current_source_verified"] is True and printed["source_review_sha256"] == revisions["new_source_review_sha256"]
formal_members = set(objects) - {LOCK} - SELF
assert all(not name.endswith(".zip") and "/repository-source/" not in name and "/official-git/" not in name for name in formal_members)
computed = ''.join(f"{sha256(read(name)).hexdigest()}  {name}\n" for name in sorted(formal_members)).encode()
if args.write:
    assert LOCK not in objects, "never replace existing immutable formal manifest"
    (ROOT / LOCK).write_bytes(computed)
    objects[LOCK] = None
assert read(LOCK) == computed, "actual formal bytes or membership changed"
if SELF & set(objects):
    assert SELF <= set(objects), "partial self-check records"
    self_record = streams(load(OUT + "/checks/artifact-verification.json"), OUT + "/checks", "artifact-verification", 0)
    assert self_record["script_sha256"] == sha256(read(SCRIPTS[-1])).hexdigest()
    printed = load(OUT + "/checks/artifact-verification.stdout.raw")
    assert printed["formal_manifest_sha256"] == sha256(computed).hexdigest()
    assert printed["formal_artifacts"] == len(formal_members)
print(json.dumps({"status": "formal_and_original_source_records_verified_not_runtime_parity", "read_mode": mode,
    "original_locked_members": 220, "original_preserved_files": 230,
    "original_manifest_sha256": OLD_SHA, "formal_artifacts": len(formal_members),
    "formal_manifest_sha256": sha256(computed).hexdigest(), "manifest_itself_read_from_git": mode != "working_tree",
    "source_review_revisions": 2, "old_review_current_failure_preserved": True,
    "new_review_is_only_selected_source_locations": True, "complete_cached_zip_reaudited_here": False,
    "whole_repository_blobs": 5491, "whole_repository_trees": 348,
    "full_parity": "not_verified", "functional_denominator": "not_established", "performance": "not_measured"}, indent=2))
