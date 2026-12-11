"""Verify fixed original/formal Fluent-Qt bytes, logs, and actual stored Git blobs.

Default is offline/read-only. --write creates one missing immutable formal
manifest; it refuses any existing manifest. Git modes read stage-0/HEAD blobs,
including the manifest itself; they never stage, checkout, fetch, build or run
upstream code. Complete ZIP/source bytes are independently checked by whole.
"""
import argparse
from hashlib import sha1, sha256
import json
import os
from pathlib import Path
import re
import subprocess

assert __debug__, "do not disable validation with -O"
ROOT = Path(__file__).resolve().parents[1]
OUT = "evidence/parity/fluent-qt"
ORIGINAL = OUT + "/original-candidate"
assert Path(__file__).resolve() == ROOT / "scripts/audit-fluent-qt-artifacts.py"
ORIGINAL_LOCK_SHA256 = "3006473c07e1314f2718b274ce46e47477329128235aea7632a0b45354bce148"
REVIEW_SHA256 = "bafa3dab7f3cf839c99a6e5f3d4872391a1482aeaf6ae8df36dde4eecb0fc420"
COMMIT = "33ab5725a2dfbf78f75971d55b6495f8491afd5c"
SCRIPTS = tuple("scripts/audit-fluent-qt" + suffix + ".py"
    for suffix in ("", "-docs", "-contracts", "-review", "-artifacts"))
SELF_RECORDS = {OUT + "/checks/artifact-verification" + suffix
    for suffix in (".stdout.raw", ".stderr.raw", ".json")}
LOCK = OUT + "/artifact-lock.sha256"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create one missing immutable working-tree manifest")
group = parser.add_mutually_exclusive_group()
group.add_argument("--git-index", action="store_true", help="read actual stage-0 index blobs")
group.add_argument("--git-head", action="store_true", help="read actual HEAD blobs")
args = parser.parse_args()
assert not (args.write and (args.git_index or args.git_head)), "Git modes are read-only"
mode = "git_index" if args.git_index else "git_head" if args.git_head else "working_tree"
if mode != "working_tree":
    assert (ROOT / "Cargo.toml").is_file(), "Git modes require scripts installed at the actual Apex root"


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
    assert result.returncode == 0, f"read-only Git command failed: {arguments}: {result.stderr.decode(errors='replace')}"
    return result.stdout


objects = {}
if mode != "working_tree":
    listing = git(["ls-files", "--stage", "-z", "--", OUT, *SCRIPTS]) if mode == "git_index" else git(
        ["ls-tree", "-r", "-z", "HEAD", "--", OUT, *SCRIPTS])
    for row in listing.split(b"\0"):
        if not row:
            continue
        header, raw_path = row.split(b"\t", 1)
        fields = header.decode().split()
        assert len(fields) == 3 and fields[0] in ("100644", "100755")
        assert fields[2] == "0" if mode == "git_index" else fields[1] == "blob"
        relative = safe(raw_path.decode("utf-8"))
        assert relative.startswith(OUT + "/") or relative in SCRIPTS, relative
        assert relative not in objects
        objects[relative] = fields[1] if mode == "git_index" else fields[2]
else:
    directory = ROOT / OUT
    assert directory.is_dir() and not directory.is_symlink()
    for path in directory.rglob("*"):
        assert not path.is_symlink() and path.resolve().is_relative_to(directory), path
        if path.is_file():
            objects[safe(path.relative_to(ROOT).as_posix())] = None
    for relative in SCRIPTS:
        assert (ROOT / relative).is_file() and not (ROOT / relative).is_symlink()
        objects[relative] = None
cache = {}


def read(relative):
    safe(relative)
    assert relative in objects, f"missing {mode} evidence member: {relative}"
    if relative not in cache:
        cache[relative] = (ROOT / relative).read_bytes() if mode == "working_tree" else git(["cat-file", "blob", objects[relative]])
    return cache[relative]


def identity(raw):
    return {"bytes": len(raw), "sha256": sha256(raw).hexdigest()}


def load(relative):
    return json.loads(read(relative))


def streams(record, prefix, stem=None, expected_exit=0):
    assert record["exit_code"] == expected_exit
    for stream in ("stdout", "stderr"):
        relative = record.get(stream + "_file", "checks/" + str(stem) + "." + stream + ".raw")
        raw = read(prefix + "/" + relative)
        assert identity(raw) == {"bytes": record[stream + "_bytes"], "sha256": record[stream + "_sha256"]}
        if expected_exit == 0 and stream == "stderr":
            assert not raw


original_raw = read(ORIGINAL + "/artifact-lock.json")
assert sha256(original_raw).hexdigest() == ORIGINAL_LOCK_SHA256
original_lock = json.loads(original_raw)
assert original_raw == (json.dumps(original_lock, sort_keys=True, indent=2, ensure_ascii=False) + "\n").encode()
assert original_lock["commit"] == COMMIT and original_lock["member_count"] == len(original_lock["members"]) == 129
original = original_lock["members"]
for relative, expected in original.items():
    assert identity(read(ORIGINAL + "/" + safe(relative))) == expected, relative
extras = {"artifact-lock.json", *original_lock["excluded_self_logs"]}
assert len(extras) == 7
original_members = {relative.removeprefix(ORIGINAL + "/") for relative in objects if relative.startswith(ORIGINAL + "/")}
assert original_members == set(original) | extras and len(original_members) == 136, "original candidate membership changed"

expected_logs = {"acquisition-freeze": 0, "acquisition-tree": 0, "acquisition-archive": 0,
    "preparation": 0, "whole-first": 0, "whole-default": 0, "docs-first": 0, "docs-default": 0,
    "contracts-first": 0, "contracts-default": 0, "review-preparation": 1,
    "review-preparation-corrected": 0, "review-first": 0, "review-default": 0,
    "evidence-finalization": 0, "artifacts-first": 0, "artifacts-default": 0}
original_script_hashes = {record["sha256"] for relative, record in original.items() if relative.endswith(".py")}
for stem, exit_code in expected_logs.items():
    record = load(ORIGINAL + "/checks/" + stem + ".json")
    streams(record, ORIGINAL, stem, exit_code)
    if exit_code == 0:
        assert record["script_sha256"] in original_script_hashes, stem
    else:
        assert sha256(read(ORIGINAL + "/historical-scripts/prepare-review-first-failed.py")).hexdigest() == record["script_sha256"]
        assert b"AssertionError" in read(ORIGINAL + "/checks/review-preparation.stderr.raw")
    if stem.startswith("artifacts-"):
        printed = load(ORIGINAL + "/checks/" + stem + ".stdout.raw")
        assert printed["lock_sha256"] == ORIGINAL_LOCK_SHA256 and printed["member_count"] == len(original)
for stem in ("whole", "docs", "contracts", "review"):
    assert read(ORIGINAL + "/checks/" + stem + "-first.stdout.raw") == read(ORIGINAL + "/checks/" + stem + "-default.stdout.raw")

record = load(OUT + "/checks/original-candidate-verification.json")
assert record["original_lock_sha256"] == ORIGINAL_LOCK_SHA256 and record["original_candidate_modified"] is False
assert record["original_locked_members"] == len(original) and record["original_preserved_files"] == len(original_members)
assert record["original_failures_preserved"] is True
assert record["script_sha256"] == sha256(read(ORIGINAL + "/audit-fluent-qt-artifacts.py")).hexdigest()
streams(record, OUT)
assert read(OUT + "/" + record["stdout_file"]) == read(ORIGINAL + "/checks/artifacts-default.stdout.raw")
for relative in record["canonical_files"]:
    assert read(OUT + "/" + relative) == read(ORIGINAL + "/" + relative), "canonical original bytes changed: " + relative

inventory = load(OUT + "/inventory.json")
assert inventory["repository"] == "calvinhxx/Fluent-Qt" and inventory["version"] == "1.13.2" and inventory["commit"] == COMMIT
assert inventory["functional_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
for relative, expected in inventory["artifact_identities"].items():
    prefix = ORIGINAL if relative.endswith(".py") else OUT
    assert identity(read(prefix + "/" + relative)) == expected, relative
metadata = load(OUT + "/repository-metadata.json")
assert metadata["repository_file_count"] == inventory["repository_file_count"] == 2255
assert metadata["git_tree_object_count"] == inventory["tree_object_count"] == 350
assert metadata["repository_uncompressed_bytes"] == inventory["repository_source_bytes"] == 44469928
assert metadata["public_api_candidate_count"] == inventory["public_api_candidate_count"] == 43653
assert metadata["source_subset_exclusions"] == [] and metadata["old_13_qml_exclusions_inherited"] is False
review_raw = read(OUT + "/source-review.json")
assert sha256(review_raw).hexdigest() == REVIEW_SHA256 and review_raw == read(ORIGINAL + "/source-review.json")
review = json.loads(review_raw)
assert review["fluent_qt_commit"] == COMMIT and review["apex_source_is_dirty_snapshot"] is True
assert review["apex_git_head"] == "44ff12b4c43e632ab09d993e9a28355ce00c9b3d"
apex_snapshots = {entry["path"]: entry for entry in review["source_files"] if entry["project"] == "apex"}
assert len(apex_snapshots) == record["original_raw_snapshot_count"] == 16
actual_snapshots = {relative.removeprefix(ORIGINAL + "/apex-source-snapshot/") for relative in objects if relative.startswith(ORIGINAL + "/apex-source-snapshot/")}
assert actual_snapshots == set(apex_snapshots)
for relative, entry in apex_snapshots.items():
    raw = read(ORIGINAL + "/apex-source-snapshot/" + relative)
    assert identity(raw) == {key: entry[key] for key in ("bytes", "sha256")}
    assert sha256(raw.replace(b"\r\n", b"\n")).hexdigest() == entry["canonical_lf_sha256"]
upstream_review = {entry["path"]: entry for entry in review["source_files"] if entry["project"] == "fluent-qt"}
selected_members = {relative.removeprefix(OUT + "/selected-source/") for relative in objects if relative.startswith(OUT + "/selected-source/")}
assert selected_members == set(upstream_review)
assert set(record["selected_source_files"]) == {"selected-source/" + relative for relative in selected_members}
for relative, entry in upstream_review.items():
    assert identity(read(OUT + "/selected-source/" + relative)) == {key: entry[key] for key in ("bytes", "sha256")}
gaps = load(OUT + "/gaps.json")
assert gaps["source_review_sha256"] == REVIEW_SHA256 and gaps["full_parity"] == "not_verified"
assert sum(len(group["source_locations"]) for group in gaps["groups"]) == len(review["sites"])
contracts = load(OUT + "/official-declared-contracts.json")
assert contracts["source_count"] == len(contracts["sources"]) == 12
for source in contracts["sources"]:
    assert identity(read(OUT + "/" + source["archived_raw_path"])) == {key: source[key] for key in ("bytes", "sha256")}
assert sum(source["bytes"] for source in contracts["sources"]) == inventory["declared_contract_source_bytes"]
frozen = load(OUT + "/frozen-version-identity.json")
selected = frozen["selected_framework"]
assert selected["repository"] == "https://github.com/calvinhxx/Fluent-Qt" and selected["version"] == "1.13.2"
assert selected["tag"] == "v1.13.2" and selected["source_commit"] == COMMIT
assert selected["selected_release"]["id"] == 473741295
for entry in frozen["selected_release_raw_sources"]:
    assert identity(read(OUT + "/" + entry["copied_as"])) == {key: entry[key] for key in ("bytes", "sha256")}
release = load(OUT + "/frozen-latest-release.raw.json")
assert release["id"] == 473741295 and release["tag_name"] == "v1.13.2" and release["published_at"] == "2026-12-08T13:00:11Z"
assert release["draft"] is False and release["prerelease"] is False
tag_raw = read(OUT + "/official-tag.raw")
assert sha1(b"tag " + str(len(tag_raw)).encode() + b"\0" + tag_raw).hexdigest() == frozen["annotated_tag_object"]
assert tag_raw.splitlines()[:3] == [("object " + COMMIT).encode(), b"type commit", b"tag v1.13.2"]

integration = load(OUT + "/checks/integrated-verification.json")
assert [entry["script"] for entry in integration["commands"]] == list(SCRIPTS[:4])
for entry, stem in zip(integration["commands"], ("whole", "docs", "contracts", "review")):
    assert sha256(read(entry["script"])).hexdigest() == entry["script_sha256"]
    streams(entry, OUT)
    assert read(OUT + "/" + entry["stdout_file"]) == read(ORIGINAL + "/checks/" + stem + "-default.stdout.raw")
    assert entry["stdout_matches_original_candidate"] is True
assert set(integration["formal_scripts"]) == set(SCRIPTS)
for relative, digest in integration["formal_scripts"].items():
    assert sha256(read(relative)).hexdigest() == digest
assert integration["original_source_review_sha256"] == REVIEW_SHA256
assert integration["original_apex_raw_snapshots_restored_not_resampled"] == len(apex_snapshots)

formal_members = set(objects) - {LOCK} - SELF_RECORDS
assert all(not relative.endswith(".zip") and "/repository-source/" not in relative and "/official-git/" not in relative for relative in formal_members)
computed = "".join(f"{sha256(read(relative)).hexdigest()}  {relative}\n" for relative in sorted(formal_members)).encode()
if args.write:
    assert LOCK not in objects, "never refresh an existing immutable formal manifest"
    (ROOT / LOCK).write_bytes(computed)
    objects[LOCK] = None
assert read(LOCK) == computed, f"formal {mode} manifest bytes or membership changed"
summary = {"status": "original_and_formal_stored_bytes_actual_logs_and_manifest_verified_not_parity",
    "read_mode": mode, "original_locked_artifact_count": len(original), "original_extra_record_count": len(extras),
    "original_lock_sha256": ORIGINAL_LOCK_SHA256, "formal_artifact_count": len(formal_members),
    "original_failed_runs_preserved": ["review-preparation"], "formal_lock_sha256": sha256(computed).hexdigest(),
    "source_review_sha256": REVIEW_SHA256, "immutable_apex_raw_snapshot_count": len(apex_snapshots),
    "source_review_file_count": len(review["source_files"]), "source_review_site_count": len(review["sites"]),
    "official_declared_source_count": len(contracts["sources"]), "whole_repository_blob_count": metadata["repository_file_count"],
    "whole_repository_tree_object_count": metadata["git_tree_object_count"],
    "formal_whole_docs_contracts_review_exit_codes": [entry["exit_code"] for entry in integration["commands"]],
    "git_manifest_itself_read": mode != "working_tree", "complete_zip_source_bytes_reverified_by_this_script": False,
    "complete_zip_source_proof": "locked raw successful whole logs; rerun audit-fluent-qt.py for complete cached bytes",
    "functional_denominator": "not_established", "full_parity": "not_verified"}
if SELF_RECORDS <= set(objects):
    final = load(OUT + "/checks/artifact-verification.json")
    assert final["script_sha256"] == sha256(read(SCRIPTS[4])).hexdigest()
    streams(final, OUT)
    saved = load(OUT + "/" + final["stdout_file"])
    assert saved["formal_lock_sha256"] == summary["formal_lock_sha256"]
    assert saved["formal_artifact_count"] == summary["formal_artifact_count"] and saved["full_parity"] == "not_verified"
else:
    assert not (SELF_RECORDS & set(objects)), "partially preserved formal artifact self record"
print(json.dumps(summary, indent=2))
