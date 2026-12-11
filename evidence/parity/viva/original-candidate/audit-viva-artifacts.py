"""Verify locked Viva candidate members/raw logs offline; --write creates first immutable lock."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

assert __debug__, "do not disable validation"
ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/viva-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-viva-artifacts.py"
COMMIT = "92ab4d138411f2c306450e58c820b96bfad12473"
LOCK = OUT / "artifact-lock.sha256"
SELF_RECORDS = {"checks/artifact-verification.stdout.raw", "checks/artifact-verification.stderr.raw", "checks/artifact-verification.json"}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create a missing immutable lock; never refresh it")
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
    assert not LOCK.exists(), "do not refresh an archived artifact lock"
    records = members()
    LOCK.write_bytes("".join(f"{sha256(path.read_bytes()).hexdigest()}  {relative}\n" for relative, path in sorted(records.items())).encode())
locked = {}
for line in LOCK.read_text().splitlines():
    digest, relative = line.split("  ", 1)
    assert re.fullmatch(r"[0-9a-f]{64}", digest) and relative not in locked
    destination = (OUT / relative).resolve()
    assert destination.is_relative_to(OUT) and not destination.is_symlink()
    locked[relative] = digest
records = members()
assert set(records) == set(locked), "candidate artifact membership changed; preserve old lock/logs"
for relative, digest in locked.items():
    assert sha256(records[relative].read_bytes()).hexdigest() == digest, f"candidate artifact bytes changed: {relative}"
freeze = json.loads((OUT / "frozen-version-identity.json").read_bytes())
selected = freeze["selected_framework"]
assert selected["repository"] == "https://github.com/vivaui/viva" and selected["version"] == "0.6.12"
assert selected["source_commit"] == COMMIT and selected["selected_release"]["id"] == 469283318
assert sha256((ROOT / freeze["manifest_path"]).read_bytes()).hexdigest() == freeze["manifest_sha256"]
for entry in freeze["selected_release_raw_sources"]:
    raw = (OUT / entry["copied_as"]).read_bytes()
    assert len(raw) == entry["bytes"] and sha256(raw).hexdigest() == entry["sha256"]
release = json.loads((OUT / "frozen-release.raw.json").read_bytes())
assert release["id"] == selected["selected_release"]["id"] and release["tag_name"] == "v0.6.12"
assert release["published_at"] == "2026-12-04T15:38:32Z" and release["draft"] is False and release["prerelease"] is False
refs = (OUT / "frozen-git-refs.raw.txt").read_text()
assert "1b46f1c4a16bb915aee32251a193c33c715323a0\trefs/tags/v0.6.12" in refs
assert COMMIT + "\trefs/tags/v0.6.12^{}" in refs
inventory = json.loads((OUT / "inventory.json").read_bytes())
assert inventory["commit"] == COMMIT and inventory["file_count"] == 3320 and inventory["tree_object_count"] == 277
assert inventory["function_denominator"] == "not_established" and inventory["full_parity"] == "not_verified"
verification = json.loads((OUT / "checks/verification.json").read_bytes())
assert [entry["script"] for entry in verification["checks"]] == ["audit-viva.py", "audit-viva-review.py"]
for entry in verification["checks"]:
    raw = (OUT / entry["script"]).read_bytes()
    assert len(raw) == entry["script_bytes"] and sha256(raw).hexdigest() == entry["script_sha256"]
    assert entry["exit_code"] == 0 and entry["stderr_bytes"] == 0
    for stream in ("stdout", "stderr"):
        raw = (OUT / entry[stream + "_path"]).read_bytes()
        assert len(raw) == entry[stream + "_bytes"] and sha256(raw).hexdigest() == entry[stream + "_sha256"]
print(json.dumps({"status": "locked_candidate_artifact_bytes_members_and_original_raw_checks_verified",
    "artifact_count": len(locked), "artifact_lock_sha256": sha256(LOCK.read_bytes()).hexdigest(),
    "commit": COMMIT, "file_count": 3320, "candidate_sha256": inventory["candidate_sha256"],
    "source_review_sha256": sha256((OUT / "source-review.json").read_bytes()).hexdigest(),
    "function_denominator": "not_established", "full_parity": "not_verified"}, indent=2))
