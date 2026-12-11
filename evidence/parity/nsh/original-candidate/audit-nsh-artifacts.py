"""Verify immutable NSH candidate artifact bytes; --write creates the first lock."""
import argparse
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/nsh-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-nsh-artifacts.py"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create first artifact lock; refuse overwriting it")
args = parser.parse_args()
LOCK = OUT / "artifact-lock.sha256"
excluded = {"artifact-lock.sha256", "artifact-verification.json", "audit-artifacts-stdout.txt", "audit-artifacts-stderr.txt"}
files = {}
for path in OUT.iterdir():
    assert not path.is_symlink()
    if path.is_file() and path.name not in excluded and path.suffix != ".zip":
        files[path.name] = path.read_bytes()
review = json.loads((OUT / "source-review.json").read_bytes())
for source in review["source_files"]:
    if source["project"] == "apex":
        relative = "apex-source-snapshot/" + source["path"]
        path = (OUT / relative).resolve()
        assert path.is_relative_to(OUT) and not path.is_symlink()
        data = path.read_bytes()
        assert sha256(data).hexdigest() == source["sha256"]
        files[relative] = data
text = "".join(f"{sha256(data).hexdigest()}  {path}\n" for path, data in sorted(files.items())).encode()
if args.write:
    assert not LOCK.exists(), "do not overwrite original artifact lock"
    LOCK.write_bytes(text)
assert LOCK.read_bytes() == text, "candidate artifact bytes or membership changed"
verification = json.loads((OUT / "verification.json").read_bytes())
assert len(verification["commands"]) == 3
for record in verification["commands"]:
    assert record["exit_code"] == 0
    for stream in ("stdout", "stderr"):
        raw = (OUT / record[f"{stream}_file"]).read_bytes()
        assert sha256(raw).hexdigest() == record[f"{stream}_sha256"]
        if stream == "stderr":
            assert not raw
assert (OUT / "audit-generate-stdout.txt").read_bytes() == (OUT / "audit-fixed-stdout.txt").read_bytes()
print(json.dumps({"status": "candidate_artifact_bytes_and_original_logs_verified_not_parity",
    "artifact_count": len(files), "artifact_lock_sha256": sha256(text).hexdigest(),
    "original_command_exit_codes": [row["exit_code"] for row in verification["commands"]],
    "full_parity": "not_verified"}, indent=2))
