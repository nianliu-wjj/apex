"""Verify immutable mygo evidence and actual logs; optional Git modes read stored blobs offline.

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
OUT = "evidence/parity/mygo"
ORIGINAL = OUT + "/original-candidate"
assert Path(__file__).resolve() == ROOT / "scripts/audit-mygo-artifacts.py"
ORIGINAL_LOCK_SHA256 = "dbed9d2047698900ac1f5d95ae28f7216c8cc00011126991ee8eba35b578673f"
REVIEW_SHA256 = "a63c4a9c74d6e84031ae481fd0315cbb0fd0d74f196c2fa316d8eb265e9693a9"
COMMIT = "a6b1443931c10e6308c5fec726ec9544ee54bba5"
SCRIPTS = ("scripts/audit-mygo.py", "scripts/audit-mygo-docs.py", "scripts/audit-mygo-review.py", "scripts/audit-mygo-artifacts.py")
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


original_lock_raw = read(ORIGINAL + "/artifact-lock.json")
assert sha256(original_lock_raw).hexdigest() == ORIGINAL_LOCK_SHA256
original_lock = json.loads(original_lock_raw)
assert original_lock_raw == (json.dumps(original_lock, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()
assert original_lock["commit"] == COMMIT and original_lock["member_count"] == len(original_lock["members"]) == 95
original = original_lock["members"]
for relative, identity in original.items():
    raw = read(ORIGINAL + "/" + safe(relative))
    assert len(raw) == identity["bytes"] and sha256(raw).hexdigest() == identity["sha256"], relative
original_extras = {"artifact-lock.json", *original_lock["excluded_self_logs"]}
assert len(original_extras) == 7
original_actual = {relative.removeprefix(ORIGINAL + "/") for relative in objects if relative.startswith(ORIGINAL + "/")}
assert original_actual == set(original) | original_extras, "original candidate membership changed"

def verify_streams(record, prefix, paths_key="path", expected_exit=0):
    assert record["exit_code"] == expected_exit
    for stream in ("stdout", "stderr"):
        raw = read(prefix + "/" + record[stream + "_" + paths_key])
        assert sha256(raw).hexdigest() == record[stream + "_sha256"]
        if stream + "_bytes" in record:
            assert len(raw) == record[stream + "_bytes"]
        if expected_exit == 0 and stream == "stderr":
            assert not raw

expected_original_logs = {"acquisition-freeze": 0, "acquisition-tree": 0, "acquisition-archive": 0,
    "whole-initial-write": 1, "whole-media-corrected-write": 0, "whole-read-only": 0,
    "documentation-initial-write": 0, "documentation-read-only": 0,
    "source-review-initial-write": 0, "source-review-read-only": 0,
    "artifacts-initial-write": 0, "artifacts-read-only": 0}
for stem, exit_code in expected_original_logs.items():
    check = json.loads(read(ORIGINAL + "/checks/" + stem + ".json"))
    verify_streams(check, ORIGINAL, expected_exit=exit_code)
    if exit_code == 0:
        assert sha256(read(ORIGINAL + "/" + check["script"])).hexdigest() == check["script_sha256"]
    else:
        assert sha256(read(ORIGINAL + "/checks/whole-initial-write-script.py.raw")).hexdigest() == check["script_sha256"]
        assert b"UnicodeDecodeError" in read(ORIGINAL + "/checks/whole-initial-write.stderr.raw")
    if stem.startswith("artifacts-"):
        printed = json.loads(read(ORIGINAL + "/" + check["stdout_path"]))
        assert printed["lock_sha256"] == ORIGINAL_LOCK_SHA256 and printed["member_count"] == len(original)
for stem, expected_exit in (("preparation-remaindering-rea", 1), ("preparation-dependent-missing-script", 2)):
    check = json.loads(read(ORIGINAL + "/checks/" + stem + ".json"))
    assert check["exit_code"] == expected_exit and check["reproduced_raw_streams_persisted"] is True
    assert check["original_tool_streams_persisted"] is False
    assert not read(ORIGINAL + "/checks/" + stem + ".stdout.raw")
    assert read(ORIGINAL + "/checks/" + stem + ".stderr.raw")
guard = json.loads(read(ORIGINAL + "/checks/preparation-remaindering-rea.json"))
assert sha256(read(ORIGINAL + "/checks/preparation-remaindering-rea-script.py.raw")).hexdigest() == guard["script_sha256"]

original_check = json.loads(read(OUT + "/checks/original-candidate-verification.json"))
assert original_check["original_lock_sha256"] == ORIGINAL_LOCK_SHA256 and original_check["original_candidate_modified"] is False
assert original_check["original_locked_members"] == len(original) and original_check["original_preserved_files"] == len(original_actual)
assert original_check["original_failures_preserved"] is True
assert original_check["script_sha256"] == sha256(read(ORIGINAL + "/audit-mygo-artifacts.py")).hexdigest()
verify_streams(original_check, OUT, "file")
assert read(OUT + "/" + original_check["stdout_file"]) == read(ORIGINAL + "/checks/artifacts-read-only.stdout.raw")
for relative in original_check["canonical_files"]:
    assert read(OUT + "/" + relative) == read(ORIGINAL + "/" + relative), "formal canonical bytes changed: " + relative

review_raw = read(OUT + "/source-review.json")
assert sha256(review_raw).hexdigest() == REVIEW_SHA256 and review_raw == read(ORIGINAL + "/source-review.json")
review = json.loads(review_raw)
assert review["mygo_commit"] == COMMIT and review["apex_source_is_dirty_snapshot"] is True
assert review["apex_git_head"] == "7564afa5bb1f38f2bbd642b71d519edeb394019d"
apex_snapshots = {entry["path"]: entry for entry in review["source_files"] if entry["project"] == "apex"}
actual_snapshots = {relative.removeprefix(OUT + "/apex-source-snapshot/") for relative in objects if relative.startswith(OUT + "/apex-source-snapshot/")}
assert actual_snapshots == set(apex_snapshots) and original_check["original_raw_snapshot_count"] == len(apex_snapshots)
for relative, entry in apex_snapshots.items():
    raw = read(OUT + "/apex-source-snapshot/" + relative)
    assert raw == read(ORIGINAL + "/apex-source-snapshot/" + relative)
    assert len(raw) == entry["bytes"] and sha256(raw).hexdigest() == entry["sha256"]
inventory = json.loads(read(OUT + "/inventory.json"))
tree = json.loads(read(OUT + "/repository-tree-identity.json"))
assert inventory["repository"] == tree["repository"] == "egoist/mygo"
assert inventory["commit"] == tree["commit"] == COMMIT and inventory["version"] == tree["version"] == "0.11.1"
assert inventory["file_count"] == tree["blob_count"] and inventory["tree_object_count"] == tree["all_tree_objects"]["count"]
assert inventory["candidate_sha256"] == "614d6e41789bff293babb425593e0e9a168de203a7dd19f932fa79a9a6bf690f"
assert inventory["function_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
for name, key in (("source-manifest.sha256", "manifest_sha256"), ("repository-git-blobs.tsv", "git_blobs_tsv_sha256"),
    ("public-api-candidates.tsv", "candidate_sha256"), ("features-and-targets.json", "metadata_sha256")):
    assert sha256(read(OUT + "/" + name)).hexdigest() == inventory[key]
docs = json.loads(read(OUT + "/documentation-contract-index.json"))
assert docs["commit"] == COMMIT and docs["page_count"] == len(docs["pages"]) == 253
assert docs["page_counts_by_root"] == {"docs": 127, "docs-zh": 126}
gaps = json.loads(read(OUT + "/gaps.json"))
assert gaps["source_review_sha256"] == REVIEW_SHA256 and gaps["full_parity"] == "not_verified"
assert gaps["documentation_contract_index_sha256"] == sha256(read(OUT + "/documentation-contract-index.json")).hexdigest()
assert sum(len(group["source_locations"]) for group in gaps["groups"]) == len(review["sites"])

frozen = json.loads(read(OUT + "/frozen-version-identity.json"))
selected = frozen["selected_framework"]
assert selected["repository"] == "https://github.com/egoist/mygo" and selected["version"] == "0.11.1" and selected["tag"] == "v0.11.1"
assert selected["source_commit"] == COMMIT and selected["selected_release"]["id"] == 465775667
assert frozen["manifest_sha256"] == "0a08109d06a008eb3a4a8082e1ee23994c8b280274552642b5d5773265ea75bb"
for entry in frozen["selected_release_raw_sources"]:
    raw = read(OUT + "/" + entry["copied_as"])
    assert len(raw) == entry["bytes"] and sha256(raw).hexdigest() == entry["sha256"]
release = json.loads(read(OUT + "/frozen-stable-release.raw.json"))
assert release["id"] == 465775667 and release["tag_name"] == "v0.11.1" and release["published_at"] == "2026-12-02T03:30:38Z"
assert release["draft"] is False and release["prerelease"] is False
refs = read(OUT + "/frozen-git-refs.raw.txt").decode("utf-8").splitlines()
assert COMMIT + "\trefs/tags/v0.11.1" in refs
latest = json.loads(read(OUT + "/frozen-latest-label.raw.json"))
assert latest["tag_name"] == selected["upstream_latest_label"]["tag_name"] == "v1.0.0-beta.11"
assert "beta" in latest["tag_name"]

integration = json.loads(read(OUT + "/checks/integrated-verification.json"))
assert [entry["script"] for entry in integration["commands"]] == list(SCRIPTS[:3])
original_logs = {SCRIPTS[0]: "whole-read-only", SCRIPTS[1]: "documentation-read-only", SCRIPTS[2]: "source-review-read-only"}
for entry in integration["commands"]:
    assert sha256(read(entry["script"])).hexdigest() == entry["script_sha256"]
    verify_streams(entry, OUT, "file")
    old = json.loads(read(ORIGINAL + "/checks/" + original_logs[entry["script"]] + ".json"))
    assert read(OUT + "/" + entry["stdout_file"]) == read(ORIGINAL + "/" + old["stdout_path"]), "formal stdout differs from original candidate"
    assert entry["stdout_matches_original_candidate"] is True
assert set(integration["formal_scripts"]) == set(SCRIPTS)
for relative, digest in integration["formal_scripts"].items():
    assert sha256(read(relative)).hexdigest() == digest
assert integration["original_source_review_sha256"] == REVIEW_SHA256
assert integration["original_apex_raw_snapshots_restored_not_resampled"] == len(apex_snapshots)

formal_members = {relative for relative in objects if relative != LOCK and relative not in SELF_RECORDS}
assert all(not relative.endswith(".zip") and "/repository-source/" not in relative and "/official-git/" not in relative for relative in formal_members)
computed = "".join(f"{sha256(read(relative)).hexdigest()}  {relative}\n" for relative in sorted(formal_members)).encode()
if args.write:
    assert LOCK not in objects, "never refresh or overwrite an existing immutable formal manifest"
    (ROOT / LOCK).write_bytes(computed)
    objects[LOCK] = None
assert read(LOCK) == computed, f"formal {mode} manifest bytes or membership changed"
summary = {"status": "original_and_formal_stored_artifact_bytes_actual_logs_and_manifest_verified_not_parity",
    "read_mode": mode, "original_locked_artifact_count": len(original), "original_extra_record_count": len(original_extras),
    "original_lock_sha256": ORIGINAL_LOCK_SHA256, "formal_artifact_count": len(formal_members),
    "original_failed_runs_preserved": ["preparation-remaindering-rea", "preparation-dependent-missing-script", "whole-initial-write"],
    "formal_lock_sha256": sha256(computed).hexdigest(), "source_review_sha256": REVIEW_SHA256,
    "original_whole_docs_review_exit_codes": [json.loads(read(ORIGINAL + "/checks/" + name + ".json"))["exit_code"] for name in original_logs.values()], "formal_whole_docs_review_exit_codes": [entry["exit_code"] for entry in integration["commands"]],
    "immutable_apex_raw_snapshot_count": len(apex_snapshots), "source_review_file_count": len(review["source_files"]),
    "source_review_site_count": len(review["sites"]), "documentation_page_count": len(docs["pages"]),
    "git_manifest_itself_read": mode != "working_tree", "function_denominator": "not_established", "full_parity": "not_verified"}
if SELF_RECORDS <= set(objects):
    final = json.loads(read(OUT + "/checks/artifact-verification.json"))
    assert final["script_sha256"] == sha256(read(SCRIPTS[3])).hexdigest()
    verify_streams(final, OUT)
    saved_summary = json.loads(read(OUT + "/" + final["stdout_path"]))
    assert saved_summary["formal_lock_sha256"] == summary["formal_lock_sha256"]
    assert saved_summary["formal_artifact_count"] == summary["formal_artifact_count"] and saved_summary["full_parity"] == "not_verified"
else:
    assert not (SELF_RECORDS & set(objects)), "partially preserved final artifact record/logs"
print(json.dumps(summary, indent=2))
