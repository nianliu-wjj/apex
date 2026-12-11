"""Verify immutable egui evidence and actual logs; optional Git modes read stored blobs offline.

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
OUT = "evidence/parity/egui"
ORIGINAL = OUT + "/original-candidate"
assert Path(__file__).resolve() == ROOT / "scripts/audit-egui-artifacts.py"
ORIGINAL_LOCK_SHA256 = "d485174969a16cb546913c97547f0697e965d07153f502f71be29fdf94c3ea69"
REVIEW_SHA256 = "fb2a94ecd7943b59135889aef786f94202aef24b70f607af3dffc0cf54b9af56"
COMMIT = "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e"
SCRIPTS = ("scripts/audit-egui.py", "scripts/audit-egui-library.py", "scripts/audit-egui-review.py", "scripts/audit-egui-artifacts.py")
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
assert len(original) == 138
for relative, digest in original.items():
    assert sha256(read(ORIGINAL + "/" + relative)).hexdigest() == digest, f"original bytes changed: {relative}"
original_extras = {"artifact-lock.sha256", "checks/artifact-verification.stdout.raw", "checks/artifact-verification.stderr.raw", "checks/artifact-verification.json"}
original_actual = {relative.removeprefix(ORIGINAL + "/") for relative in objects if relative.startswith(ORIGINAL + "/")}
assert original_actual == set(original) | original_extras, "original candidate membership changed"

PRELIMINARY = ORIGINAL + "/preliminary-candidate"
preliminary_lock = read(PRELIMINARY + "/artifact-lock.sha256")
assert sha256(preliminary_lock).hexdigest() == "e94f684996ed78ef9ab3d9d688c75fb5d0ab0d39528ac1b964025624f73d7c7f"
preliminary = parse_lock(preliminary_lock)
assert len(preliminary) == 67
for relative, digest in preliminary.items():
    assert sha256(read(PRELIMINARY + "/" + relative)).hexdigest() == digest, f"original preliminary bytes changed: {relative}"
preliminary_extras = {"artifact-lock.sha256", "preliminary-failure.stdout.raw", "preliminary-failure.stderr.raw", "preliminary-failure.json"}
preliminary_actual = {relative.removeprefix(PRELIMINARY + "/") for relative in objects if relative.startswith(PRELIMINARY + "/")}
assert preliminary_actual == set(preliminary) | preliminary_extras
failure = json.loads(read(PRELIMINARY + "/preliminary-failure.json"))
assert failure["exit_code"] == 1 and failure["readonly_failure_streams_persisted"] is True
assert failure["original_locked_members_verified_byte_identical_before_archive"] == 67
assert not read(PRELIMINARY + "/preliminary-failure.stdout.raw")
assert b"refs/tags/0.38.0" in read(PRELIMINARY + "/preliminary-failure.stderr.raw")
assert sha256(read(PRELIMINARY + "/audit-egui-artifacts.py")).hexdigest() == "0b78640de87797f46c24717dc03e2f9ea6286c5e0e010544518a88647740aefb"
review_raw = read(OUT + "/source-review.json")
assert sha256(review_raw).hexdigest() == REVIEW_SHA256 and review_raw == read(ORIGINAL + "/source-review.json")
review = json.loads(review_raw)
assert review["egui_commit"] == COMMIT and review["apex_source_is_dirty_snapshot"] is True
assert review["apex_git_head"] == "671ed71c2650f8223dcc9b2e5d951965c8e21ad7"
assert len(review["source_files"]) == 27 and len(review["sites"]) == 41
apex_snapshots = 0
for entry in review["source_files"]:
    if entry["project"] == "apex":
        relative = "apex-source-snapshot/" + entry["path"]
        raw = read(OUT + "/" + relative)
        assert raw == read(ORIGINAL + "/" + relative) and sha256(raw).hexdigest() == entry["sha256"]
        apex_snapshots += 1
assert apex_snapshots == 15
inventory = json.loads(read(OUT + "/inventory.json"))
assert inventory["commit"] == COMMIT and inventory["file_count"] == 936 and inventory["tree_object_count"] == 175
assert inventory["candidate_sha256"] == "34477e3b850034c61d0adc674cc8df714a295e32cb2a7bc4e39fe41d23510a34"
assert inventory["function_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
for name in ('frozen-version-identity.json', 'frozen-release.raw.json', 'frozen-git-tags.raw.txt', 'frozen-crates-io.raw.json', 'archive-receipt.json', 'rest-commit-attempt.json', 'rest-commit-response.raw', 'repository-tree-identity.json', 'repository-tree-identity-corrected.json', 'official-commit.raw', 'official-root-tree.raw', 'official-ls-tree.raw', 'official-git-trees.batch', 'official-full-tree.json', 'source-manifest.sha256', 'repository-git-blobs.tsv', 'public-api-candidates.tsv', 'features-and-targets.json', 'inventory.json', 'source-review.json', 'gaps.md', 'apex-map.json', 'published-crate-identity.json', 'published-crate-vcs-info.raw.json', 'published-crate-source-manifest.sha256', 'preparation-incidents.json'):
    assert read(OUT + "/" + name) == read(ORIGINAL + "/" + name), f"formal canonical identity changed: {name}"

frozen = json.loads(read(OUT + "/frozen-version-identity.json"))
selected = frozen["selected_framework"]
assert selected["repository"] == "https://github.com/emilk/egui" and selected["version"] == selected["tag"] == "0.38.0"
assert selected["source_commit"] == COMMIT and selected["selected_release"]["id"] == 465087616
assert frozen["manifest_sha256"] == "0a08109d06a008eb3a4a8082e1ee23994c8b280274552642b5d5773265ea75bb"
for entry in frozen["selected_release_raw_sources"]:
    raw = read(OUT + "/" + entry["copied_as"])
    assert len(raw) == entry["bytes"] and sha256(raw).hexdigest() == entry["sha256"]
release = json.loads(read(OUT + "/frozen-release.raw.json"))
assert release["id"] == 465087616 and release["tag_name"] == "0.38.0" and release["published_at"] == "2026-12-01T16:52:42Z"
assert release["draft"] is False and release["prerelease"] is False
refs = read(OUT + "/frozen-git-tags.raw.txt").decode("utf-8").splitlines()
assert "661c50d83de6d5aa5a6fb87225d4f9a52c5a37a1\trefs/tags/0.38.0" in refs
assert COMMIT + "\trefs/tags/0.38.0^{}" in refs
crate = json.loads(read(OUT + "/published-crate-identity.json"))
assert crate["source_commit"] == "21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67" and crate["repository_tag_commit"] == COMMIT
assert crate["archive_sha256"] == "e31ec8afef9124ff0d878187fc02023e61af8823e328bbefd4a4c2b112ca438b" and crate["archive_bytes"] == 531173 and crate["file_count"] == 152
assert crate["repository_and_published_crate_equivalence"] == "not_inferred"
rest = json.loads(read(OUT + "/rest-commit-response.raw"))
assert rest["sha"] == COMMIT and [parent["sha"] for parent in rest["parents"]] == [crate["source_commit"]]
correction = json.loads(read(OUT + "/repository-tree-identity-corrected.json"))
assert correction["repository"] == "emilk/egui" and correction["tag"] == "0.38.0" and correction["commit"] == COMMIT
assert sha256(read(OUT + "/repository-tree-identity.json")).hexdigest() == correction["original_descriptor_sha256"] == "2494b3d857fb21f32564659da702fcafbce3c4afa09485cc1318e1045bf90cc2"
mapping = json.loads(read(OUT + "/apex-map.json"))
assert mapping["source_review_sha256"] == REVIEW_SHA256 and mapping["full_parity"] == "not_verified" and mapping["group_count_is_not_feature_denominator"]
assert len(mapping["groups"]) == 6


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
assert [entry["script"] for entry in original_verification["checks"]] == ["audit-egui.py", "audit-egui-library.py", "audit-egui-review.py"]
for entry in original_verification["checks"]:
    raw = read(ORIGINAL + "/" + entry["script"])
    assert len(raw) == entry["script_bytes"] and sha256(raw).hexdigest() == entry["script_sha256"]
    verify_streams(entry, ORIGINAL)
initial_review = json.loads(read(ORIGINAL + "/checks/source-review-initial-capture.json"))
assert initial_review["arguments"][-1] == "--write"
assert sha256(read(ORIGINAL + "/audit-egui-review.py")).hexdigest() == initial_review["script_sha256"]
verify_streams(initial_review, ORIGINAL)
original_artifact = json.loads(read(ORIGINAL + "/checks/artifact-verification.json"))
assert original_artifact["script_sha256"] == sha256(read(ORIGINAL + "/audit-egui-artifacts.py")).hexdigest()
verify_streams(original_artifact, ORIGINAL)
original_check = json.loads(read(OUT + "/checks/original-candidate-verification.json"))
assert original_check["original_lock_sha256"] == ORIGINAL_LOCK_SHA256 and original_check["original_candidate_modified"] is False
assert original_check["script_sha256"] == sha256(read(ORIGINAL + "/audit-egui-artifacts.py")).hexdigest()
verify_streams(original_check, OUT, "file")
integration = json.loads(read(OUT + "/checks/integrated-verification.json"))
assert [entry["script"] for entry in integration["commands"]] == list(SCRIPTS[:3])
for entry in integration["commands"]:
    assert sha256(read(entry["script"])).hexdigest() == entry["script_sha256"]
    verify_streams(entry, OUT, "file")
    original_name = entry["script"].removeprefix("scripts/")
    old = next(item for item in original_verification["checks"] if item["script"] == original_name)
    assert read(OUT + "/" + entry["stdout_file"]) == read(ORIGINAL + "/" + old["stdout_path"]), "formal stdout differs from original candidate"
for relative, digest in integration["formal_scripts"].items():
    assert relative in SCRIPTS and sha256(read(relative)).hexdigest() == digest
assert set(integration["formal_scripts"]) == set(SCRIPTS)
precheck = json.loads(read(OUT + "/checks/artifact-preparation-failure.json"))
assert precheck["exit_code"] == 1 and precheck["formal_manifest_created"] is False and precheck["source_resampled"] is False
failed_script = read(OUT + "/" + precheck["script_archive"])
assert len(failed_script) == precheck["script_bytes"] and sha256(failed_script).hexdigest() == precheck["script_sha256"]
assert b"assert apex_snapshots == 14" in failed_script
for stream in ("stdout", "stderr"):
    raw = read(OUT + "/" + precheck[stream + "_path"])
    assert len(raw) == precheck[stream + "_bytes"] and sha256(raw).hexdigest() == precheck[stream + "_sha256"]
assert b"apex_snapshots == 14" in read(OUT + "/" + precheck["stderr_path"])
initial_integration = json.loads(read(OUT + "/checks/integrated-verification-initial.json"))
assert [entry["script"] for entry in initial_integration["commands"]] == list(SCRIPTS[:3])
assert initial_integration["formal_scripts"][SCRIPTS[3]] == precheck["script_sha256"]
for entry in initial_integration["commands"]:
    assert sha256(read(entry["script"])).hexdigest() == entry["script_sha256"]
    verify_streams(entry, OUT, "file")
    old = next(item for item in original_verification["checks"] if item["script"] == entry["script"].removeprefix("scripts/"))
    assert read(OUT + "/" + entry["stdout_file"]) == read(ORIGINAL + "/" + old["stdout_path"])
formal_members = {relative for relative in objects if relative != LOCK and relative not in SELF_RECORDS}
assert all(not relative.endswith(".zip") and "/repository-source/" not in relative and "/official-git/" not in relative for relative in formal_members)
computed = "".join(f"{sha256(read(relative)).hexdigest()}  {relative}\n" for relative in sorted(formal_members)).encode()
if args.write and LOCK not in objects:
    (ROOT / LOCK).write_bytes(computed)
    objects[LOCK] = None
assert read(LOCK) == computed, f"formal {mode} manifest bytes or membership changed"
summary = {"status": "original_and_formal_stored_artifact_bytes_actual_logs_and_manifest_verified_not_parity",
    "read_mode": mode, "original_locked_artifact_count": 138, "original_extra_record_count": 4,
    "original_lock_sha256": ORIGINAL_LOCK_SHA256, "formal_artifact_count": len(formal_members),
    "original_preliminary_locked_artifact_count": 67, "original_preliminary_extra_record_count": 4,
    "original_preliminary_crlf_failure_exit_code": 1, "original_preliminary_failure_and_descriptor_preserved": True,
    "repository_and_published_crate_equivalence": "not_inferred",
    "formal_precheck_snapshot_statistic_failure_exit_code": 1, "formal_precheck_failure_and_initial_logs_preserved": True,
    "formal_lock_sha256": sha256(computed).hexdigest(), "source_review_sha256": REVIEW_SHA256,
    "original_whole_review_exit_codes": [entry["exit_code"] for entry in original_verification["checks"]],
    "formal_whole_review_exit_codes": [entry["exit_code"] for entry in integration["commands"]],
    "immutable_apex_raw_snapshot_count": apex_snapshots, "git_manifest_itself_read": mode != "working_tree",
    "function_denominator": "not_established", "full_parity": "not_verified"}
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
