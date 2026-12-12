"""Record all inert proposal artifact identities except this resulting manifest."""

from pathlib import Path
import hashlib
import json

out = Path(__file__).resolve().parent
target = out / "artifact-manifest.json"
items = []
for path in sorted(out.rglob("*")):
    if not path.is_file() or path == target:
        continue
    raw = path.read_bytes()
    items.append({
        "path": path.relative_to(out).as_posix(),
        "bytes_raw": len(raw),
        "sha256_raw": hashlib.sha256(raw).hexdigest(),
        "bytes_lf": len(raw.replace(b"\r\n", b"\n")),
        "sha256_lf": hashlib.sha256(raw.replace(b"\r\n", b"\n")).hexdigest(),
    })
target.write_text(json.dumps({"files": items, "self_excluded": True,
                              "rust_tests": "not_run"}, indent=2) + "\n", encoding="utf-8")
print(json.dumps({"artifact_count": len(items),
                  "manifest_sha256_raw": hashlib.sha256(target.read_bytes()).hexdigest()}))
