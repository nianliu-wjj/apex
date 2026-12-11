"""Verify the locked egui candidate bytes and raw checks offline; default is read-only.

--write creates only a missing lock and never refreshes it. This is source/artifact
identity, not functional parity, platform execution or performance certification.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

assert __debug__, "do not disable identity checks with -O"
ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-egui-artifacts.py"
COMMIT = "41b4e10d14ab9f0ca6cf19c0074a9c1f13813f9e"
CRATE_COMMIT = "21a8dcf42b84f2e8cbdcfd8b2b414488535d0d67"
LOCK = OUT / "artifact-lock.sha256"
SELF_RECORDS = {"checks/artifact-verification.stdout.raw", "checks/artifact-verification.stderr.raw", "checks/artifact-verification.json"}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create only first immutable artifact lock")
args = parser.parse_args()

def members():
    result = {}
    for path in OUT.rglob("*"):
        relative = path.relative_to(OUT).as_posix()
        if relative.startswith(("repository-source/", "official-git/")):
            continue
        assert not path.is_symlink(), relative
        if path.is_file() and relative != LOCK.name and relative not in SELF_RECORDS and not relative.endswith(".zip"):
            assert path.resolve().is_relative_to(OUT)
            result[relative] = path
    return result

if args.write:
    assert not LOCK.exists(), "never overwrite old candidate membership or raw-byte lock"
    records = members()
    LOCK.write_bytes("".join(f"{sha256(path.read_bytes()).hexdigest()}  {name}\n" for name, path in sorted(records.items())).encode())
locked = {}
for line in LOCK.read_bytes().decode("utf-8").splitlines():
    digest, relative = line.split("  ", 1)
    assert re.fullmatch(r"[0-9a-f]{64}", digest) and relative not in locked
    destination = (OUT / relative).resolve()
    assert destination.is_relative_to(OUT) and not destination.is_symlink()
    locked[relative] = digest
records = members()
assert set(records) == set(locked), "candidate membership changed; preserve original lock/logs and move new helper outside"
for relative, digest in locked.items():
    assert sha256(records[relative].read_bytes()).hexdigest() == digest, f"candidate bytes changed: {relative}"
freeze = json.loads((OUT / "frozen-version-identity.json").read_bytes())
selected = freeze["selected_framework"]
assert selected["repository"] == "https://github.com/emilk/egui" and selected["version"] == "0.38.0" and selected["tag"] == "0.38.0"
assert selected["source_commit"] == COMMIT and selected["selected_release"]["id"] == 465087616
assert sha256((ROOT / freeze["manifest_path"]).read_bytes()).hexdigest() == freeze["manifest_sha256"]
for entry in freeze["selected_release_raw_sources"]:
    raw = (OUT / entry["copied_as"]).read_bytes()
    assert len(raw) == entry["bytes"] and sha256(raw).hexdigest() == entry["sha256"]
release = json.loads((OUT / "frozen-release.raw.json").read_bytes())
assert release["id"] == 465087616 and release["tag_name"] == "0.38.0"
assert release["published_at"] == "2026-12-01T16:52:42Z" and release["draft"] is False and release["prerelease"] is False
refs = (OUT / "frozen-git-tags.raw.txt").read_bytes().decode("utf-8")
assert "661c50d83de6d5aa5a6fb87225d4f9a52c5a37a1\trefs/tags/0.38.0" in refs.splitlines()
assert COMMIT + "\trefs/tags/0.38.0^{}" in refs.splitlines()
raw_rest = (OUT / "rest-commit-response.raw").read_bytes()
attempt = json.loads((OUT / "rest-commit-attempt.json").read_bytes())
assert attempt["status"] == 200 and len(raw_rest) == attempt["bytes"] and sha256(raw_rest).hexdigest() == attempt["sha256"]
rest = json.loads(raw_rest)
assert rest["sha"] == COMMIT and rest["tree"]["sha"] == "51c2841664178dddb10abbc0dd9d57fd35ac6a84"
assert [entry["sha"] for entry in rest["parents"]] == [CRATE_COMMIT]
original = (OUT / "repository-tree-identity.json").read_bytes()
correction = json.loads((OUT / "repository-tree-identity-corrected.json").read_bytes())
assert sha256(original).hexdigest() == correction["original_descriptor_sha256"] == "2494b3d857fb21f32564659da702fcafbce3c4afa09485cc1318e1045bf90cc2"
assert correction["repository"] == "emilk/egui" and correction["tag"] == "0.38.0" and correction["commit"] == COMMIT
assert correction["corrected_fields"] == {"repository": {"from": "eguiui/egui", "to": "emilk/egui"}, "tag": {"from": "v0.38.0", "to": "0.38.0"}}
assert any("https://github.com/emilk/egui.git" in entry["command"] and COMMIT in entry["command"] for entry in correction["read_commands"])
inventory = json.loads((OUT / "inventory.json").read_bytes())
assert inventory["commit"] == COMMIT and inventory["file_count"] == 936 and inventory["tree_object_count"] == 175
assert inventory["function_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
crate = json.loads((OUT / "published-crate-identity.json").read_bytes())
assert crate["source_commit"] == CRATE_COMMIT and crate["repository_tag_commit"] == COMMIT
assert crate["archive_sha256"] == "e31ec8afef9124ff0d878187fc02023e61af8823e328bbefd4a4c2b112ca438b" and crate["file_count"] == 152
assert crate["repository_and_published_crate_equivalence"] == "not_inferred"
verification = json.loads((OUT / "checks/verification.json").read_bytes())
assert [entry["script"] for entry in verification["checks"]] == ["audit-egui.py", "audit-egui-library.py", "audit-egui-review.py"]
initial = json.loads((OUT / "checks/source-review-initial-capture.json").read_bytes())
assert initial["arguments"][-1] == "--write"
for entry in [*verification["checks"], initial]:
    raw = (OUT / entry["script"]).read_bytes()
    assert len(raw) == entry["script_bytes"] and sha256(raw).hexdigest() == entry["script_sha256"]
    assert entry["exit_code"] == 0 and entry["stderr_bytes"] == 0
    for stream in ("stdout", "stderr"):
        raw = (OUT / entry[stream + "_path"]).read_bytes()
        assert len(raw) == entry[stream + "_bytes"] and sha256(raw).hexdigest() == entry[stream + "_sha256"]
review = json.loads((OUT / "source-review.json").read_bytes())
mapping = json.loads((OUT / "apex-map.json").read_bytes())
assert review["egui_commit"] == COMMIT and mapping["source_review_sha256"] == sha256((OUT / "source-review.json").read_bytes()).hexdigest()
assert review["apex_source_is_dirty_snapshot"] and mapping["apex_source_is_dirty_snapshot"]
assert review["full_parity"] == mapping["full_parity"] == "not_verified"
assert len(review["source_files"]) == 27 and len(review["sites"]) == 41
assert len(mapping["groups"]) == 6 and mapping["group_count_is_not_feature_denominator"]
preliminary = OUT / "preliminary-candidate"
preliminary_lock = (preliminary / "artifact-lock.sha256").read_bytes()
assert sha256(preliminary_lock).hexdigest() == "e94f684996ed78ef9ab3d9d688c75fb5d0ab0d39528ac1b964025624f73d7c7f"
original_members = {}
for line in preliminary_lock.decode("utf-8").splitlines():
    digest, name = line.split("  ", 1)
    assert name not in original_members
    path = (preliminary / name).resolve()
    assert path.is_relative_to(preliminary) and not path.is_symlink()
    assert sha256(path.read_bytes()).hexdigest() == digest, f"preliminary original artifact changed: {name}"
    original_members[name] = digest
assert len(original_members) == 67
preliminary_names = {path.relative_to(preliminary).as_posix() for path in preliminary.rglob("*") if path.is_file()}
assert preliminary_names == set(original_members) | {"artifact-lock.sha256", "preliminary-failure.stdout.raw", "preliminary-failure.stderr.raw", "preliminary-failure.json"}
failed = json.loads((preliminary / "preliminary-failure.json").read_bytes())
assert failed["exit_code"] == 1 and failed["readonly_failure_streams_persisted"]
assert b"refs/tags/0.38.0" in (preliminary / "preliminary-failure.stderr.raw").read_bytes()
for entry in review["source_files"]:
    if entry["project"] == "apex":
        saved = (OUT / "apex-source-snapshot" / entry["path"]).read_bytes()
        assert len(saved) == entry["bytes"] and sha256(saved).hexdigest() == entry["sha256"]
print(json.dumps({"status": "locked_candidate_members_raw_bytes_and_original_checks_verified_not_parity",
    "artifact_count": len(locked), "artifact_lock_sha256": sha256(LOCK.read_bytes()).hexdigest(),
    "original_preliminary_artifact_count": 67, "original_preliminary_artifacts_and_failure_preserved": True,
    "commit": COMMIT, "published_crate_commit": CRATE_COMMIT,
    "repository_and_crate_equivalence": "not_inferred", "file_count": 936,
    "candidate_sha256": inventory["candidate_sha256"], "source_review_sha256": mapping["source_review_sha256"],
    "function_denominator": "not_established", "full_parity": "not_verified"}, indent=2))
