"""Preserve all license/notice named source files once; no legal inference."""
from hashlib import sha256
import json
from pathlib import Path
import re

OUT = Path(__file__).resolve().parent
SOURCE = OUT / "repository-source/Jalium.UI-73d582762a99e6eec320739b0c79d530aeab16ff"
assert not (OUT / "license-and-notice-navigation.json").exists()
manifest = {line.split("  ", 1)[1]: line.split("  ", 1)[0]
    for line in (OUT / "repository-manifest.sha256").read_text().splitlines()}
rows = []
for path in sorted(manifest):
    if not re.search(r"license|licence|copying|notice", Path(path).name, re.I):
        continue
    raw = (SOURCE / path).read_bytes()
    assert sha256(raw).hexdigest() == manifest[path]
    destination = OUT / "official-contract-source" / path
    if destination.exists():
        assert destination.read_bytes() == raw
    else:
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(raw)
    rows.append({"path": path, "bytes": len(raw), "sha256": sha256(raw).hexdigest(), "legal_or_runtime_acceptance_not_inferred": True})
record = {"repository": "VeryJokerJal/Jalium.UI", "commit": "73d582762a99e6eec320739b0c79d530aeab16ff",
    "license_or_notice_named_files": len(rows), "members": rows,
    "supplemental_notice_included_without_changing_original_whole_license_tag": True,
    "full_parity": "not_verified"}
(OUT / "license-and-notice-navigation.json").write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(json.dumps({"license_or_notice_named_files": len(rows), "full_parity": "not_verified"}, indent=2))
