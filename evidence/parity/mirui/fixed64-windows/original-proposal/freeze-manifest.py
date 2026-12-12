"""Freeze this proposal's artifact identity without running Rust."""

import hashlib
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent
manifest_path = OUT / "artifact-manifest.json"
records = []
for path in sorted(OUT.rglob("*")):
    if not path.is_file() or path == manifest_path:
        continue
    assert not path.is_symlink()
    data = path.read_bytes()
    normalized = data.replace(b"\r\n", b"\n")
    records.append({"path": path.relative_to(OUT).as_posix(), "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(), "lf_bytes": len(normalized), "lf_sha256": hashlib.sha256(normalized).hexdigest()})
manifest = {"schema_version": 1, "repository": "W-Mai/mirui", "stable_tag": "v0.61.1", "commit": "7fcb3b33cc083fdd9635b9a300d72854d3b7b624", "root_tree": "d835b67b9e7f4c04e57d9d65f86e259bdf55f252", "requested_cutoff_date": "2026-12-11", "artifact_count": len(records), "manifest_self_excluded": True, "rust_execution": "not_run", "performance_acceptance": None, "artifacts": records}
manifest_path.write_bytes((json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode())
print(json.dumps({"artifact_count": len(records), "manifest_sha256": hashlib.sha256(manifest_path.read_bytes()).hexdigest(), "patch_sha256": hashlib.sha256((OUT / "apex-fixed64.patch").read_bytes()).hexdigest()}, indent=2))
