"""Read-only verification of every frozen proposal artifact."""

import hashlib
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent
manifest_path = OUT / "artifact-manifest.json"
manifest = json.loads(manifest_path.read_bytes())
expected = {record["path"] for record in manifest["artifacts"]}
actual = {path.relative_to(OUT).as_posix() for path in OUT.rglob("*") if path.is_file() and path != manifest_path}
assert expected == actual, {"missing": sorted(expected - actual), "extra": sorted(actual - expected)}
for record in manifest["artifacts"]:
    path = OUT / record["path"]
    assert not path.is_symlink()
    data = path.read_bytes()
    normalized = data.replace(b"\r\n", b"\n")
    assert len(data) == record["bytes"] and hashlib.sha256(data).hexdigest() == record["sha256"]
    assert len(normalized) == record["lf_bytes"] and hashlib.sha256(normalized).hexdigest() == record["lf_sha256"]
print(json.dumps({"artifacts_verified": len(expected), "manifest_sha256": hashlib.sha256(manifest_path.read_bytes()).hexdigest(), "rust_execution": "not_run"}, indent=2))
