"""Verify original NSH bytes and new formal artifact lock; default mode is read-only/offline."""
import argparse
from hashlib import sha256
import json
from pathlib import Path

assert __debug__, "do not disable validation with -O"
ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "evidence/parity/nsh"
ORIGINAL = OUT / "original-candidate"
assert Path(__file__).resolve() == ROOT / "scripts/audit-nsh-artifacts.py"
ORIGINAL_LOCK_SHA256 = "bf52f36400c879d5949a64a2af2f03e5d543c60fd3a6114433cf473a166edfc1"
REVIEW_SHA256 = "978b35d0603054a34ab46785e13373b99e1580eb14fb62b5c1c4671342e087b3"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first missing formal lock; never overwrite a lock")
args = parser.parse_args()
original_lock = (ORIGINAL / "artifact-lock.sha256").read_bytes()
assert sha256(original_lock).hexdigest() == ORIGINAL_LOCK_SHA256
original_files = set()
for line in original_lock.decode().splitlines():
    digest, relative = line.split("  ", 1)
    path = (ORIGINAL / relative).resolve()
    assert path.is_relative_to(ORIGINAL) and not path.is_symlink()
    assert sha256(path.read_bytes()).hexdigest() == digest, f"original candidate bytes changed: {relative}"
    assert relative not in original_files
    original_files.add(relative)
assert len(original_files) == 42
original_extras = {"artifact-lock.sha256", "artifact-verification.json", "audit-artifacts-stdout.txt", "audit-artifacts-stderr.txt"}
actual_original = set()
for path in ORIGINAL.rglob("*"):
    assert not path.is_symlink() and path.resolve().is_relative_to(ORIGINAL)
    if path.is_file():
        actual_original.add(path.relative_to(ORIGINAL).as_posix())
assert actual_original == original_files | original_extras
assert sha256((OUT / "source-review.json").read_bytes()).hexdigest() == REVIEW_SHA256
assert (OUT / "source-review.json").read_bytes() == (ORIGINAL / "source-review.json").read_bytes()
review = json.loads((OUT / "source-review.json").read_bytes())
assert review["apex_source_is_dirty_snapshot"] is True
assert review["apex_git_head"] == "3644d8cae39f4ff46632fb7eebc0a50f99b4a6b5"
for entry in review["source_files"]:
    if entry["project"] == "apex":
        relative = "apex-source-snapshot/" + entry["path"]
        assert (OUT / relative).read_bytes() == (ORIGINAL / relative).read_bytes()
        assert sha256((OUT / relative).read_bytes()).hexdigest() == entry["sha256"]
original_verification = json.loads((ORIGINAL / "verification.json").read_bytes())
assert len(original_verification["commands"]) == 3
for record in original_verification["commands"]:
    assert record["exit_code"] == 0
    for stream in ("stdout", "stderr"):
        raw = (ORIGINAL / record[f"{stream}_file"]).read_bytes()
        assert sha256(raw).hexdigest() == record[f"{stream}_sha256"]
        if stream == "stderr":
            assert not raw
extra = json.loads((ORIGINAL / "artifact-verification.json").read_bytes())
assert extra["exit_code"] == 0
for stream in ("stdout", "stderr"):
    raw = (ORIGINAL / f"audit-artifacts-{stream}.txt").read_bytes()
    assert sha256(raw).hexdigest() == extra[f"{stream}_sha256"]
    if stream == "stderr":
        assert not raw
assert (ORIGINAL / "audit-generate-stdout.txt").read_bytes() == (ORIGINAL / "audit-fixed-stdout.txt").read_bytes()
integration = json.loads((OUT / "checks/integrated-verification.json").read_bytes())
assert len(integration["commands"]) == 2
for record in integration["commands"]:
    assert record["exit_code"] == 0
    assert sha256((ROOT / record["script"]).read_bytes()).hexdigest() == record["script_sha256"]
    for stream in ("stdout", "stderr"):
        raw = (OUT / record[f"{stream}_file"]).read_bytes()
        assert sha256(raw).hexdigest() == record[f"{stream}_sha256"]
        if stream == "stderr":
            assert not raw
assert (OUT / "checks/audit-fixed-stdout.txt").read_bytes() == (ORIGINAL / "audit-fixed-stdout.txt").read_bytes()
assert (OUT / "checks/audit-review-stdout.txt").read_bytes() == (ORIGINAL / "audit-review-stdout.txt").read_bytes()
excluded = {"artifact-lock.sha256", "checks/audit-artifacts-stdout.txt", "checks/audit-artifacts-stderr.txt", "checks/artifact-verification.json"}
files = {}
for path in OUT.rglob("*"):
    assert not path.is_symlink() and path.resolve().is_relative_to(OUT)
    if path.is_file() and path.relative_to(OUT).as_posix() not in excluded:
        assert path.suffix != ".zip", "source archives must stay in target cache"
        files[path.relative_to(ROOT).as_posix()] = path.read_bytes()
for relative in ("scripts/audit-nsh.py", "scripts/audit-nsh-review.py", "scripts/audit-nsh-artifacts.py"):
    files[relative] = (ROOT / relative).read_bytes()
lock = "".join(f"{sha256(raw).hexdigest()}  {path}\n" for path, raw in sorted(files.items())).encode()
destination = OUT / "artifact-lock.sha256"
if args.write and not destination.exists():
    destination.write_bytes(lock)
assert destination.read_bytes() == lock, "formal evidence bytes or membership changed"
print(json.dumps({"status": "original_and_formal_artifact_bytes_and_actual_logs_verified_not_parity",
    "original_locked_artifact_count": 42, "original_extra_record_count": 4,
    "original_lock_sha256": ORIGINAL_LOCK_SHA256, "formal_artifact_count": len(files),
    "formal_lock_sha256": sha256(lock).hexdigest(), "source_review_sha256": REVIEW_SHA256,
    "original_exit_codes": [row["exit_code"] for row in original_verification["commands"]],
    "formal_whole_review_exit_codes": [row["exit_code"] for row in integration["commands"]],
    "full_parity": "not_verified"}, indent=2))
