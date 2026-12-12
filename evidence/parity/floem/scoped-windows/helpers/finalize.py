"""Add current frozen-binary read observations and make the final target seal."""
from datetime import datetime, timezone
from hashlib import sha256
import importlib.util
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CANDIDATE = HERE / "candidate"
OUT = CANDIDATE / "evidence/parity/floem/scoped-windows"
records = []
for name, directory, executable in (("scoped-multi", "floem-scoped-native-frozen-001", "scoped_multi_view.exe"),
                                   ("fluent-multi", "floem-scoped-fluent-frozen-001", "fluent_multi_view.exe")):
    frozen = ROOT / "target/reference" / directory
    source_before = (frozen / "source.json").read_bytes()
    before = (frozen / executable).read_bytes()
    source_after = (frozen / "source.json").read_bytes()
    after = (frozen / executable).read_bytes()
    identity = json.loads((OUT / "frozen" / name / "binary.json").read_bytes())
    digest = {"sha256": sha256(before).hexdigest(), "bytes": len(before)}
    if before != after or source_before != source_after or digest != {"sha256": identity["sha256"], "bytes": identity["bytes"]}:
        raise ValueError("current frozen binary changed")
    if sha256(source_before).hexdigest() != identity["source_snapshot_sha256"] or len(json.loads(source_before)) != 682:
        raise ValueError("current frozen source identity changed")
    records.append({"name": name, "original_binary_path": (frozen / executable).relative_to(ROOT).as_posix(),
        "binary_before": digest, "binary_after": {"sha256": sha256(after).hexdigest(), "bytes": len(after)},
        "binary_before_after_raw_identical": True, "source_before_after_raw_identical": True,
        "source_snapshot_sha256": sha256(source_before).hexdigest(), "source_file_count": 682})
path = OUT / "frozen-binary-read-verification.json"
if path.exists():
    raise ValueError("do not refresh frozen binary read observation")
value = {"observed_at_utc": datetime.now(timezone.utc).isoformat(), "records": records,
    "observation_scope": "current frozen artifacts after native collection; outer runtime before/after comes from preserved collector records",
    "native_executed": False, "cargo_executed": False, "binary_payload_copied": False, "whole_worktree_source_scan": False}
path.write_bytes((json.dumps(value, indent=2) + "\n").encode())
(OUT / "helpers/finalize.py").write_bytes((HERE / "finalize.py").read_bytes())
spec = importlib.util.spec_from_file_location("scoped_audit", HERE / "audit-floem-scoped-windows.py")
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
summary = audit.derive(audit.Reader(CANDIDATE))
(OUT / "test-summary.json").write_bytes((json.dumps(summary, indent=2, ensure_ascii=False) + "\n").encode())
manifest_path = OUT / "artifact-manifest.json"
manifest = json.loads(manifest_path.read_bytes())
files = []
for path in sorted(OUT.rglob("*")):
    if path.is_file() and path != manifest_path:
        raw = path.read_bytes()
        files.append({"path": path.relative_to(OUT).as_posix(), "bytes": len(raw), "sha256": sha256(raw).hexdigest()})
manifest["files"] = files
manifest["artifact_count"] = len(files)
manifest["artifact_bytes"] = sum(row["bytes"] for row in files)
manifest_path.write_bytes((json.dumps(manifest, indent=2, ensure_ascii=False) + "\n").encode())
digest = sha256(manifest_path.read_bytes()).hexdigest()
raw = (HERE / "audit-floem-scoped-windows.py").read_bytes()
auditor = CANDIDATE / "scripts/audit-floem-scoped-windows.py"
auditor.write_bytes(raw.replace(b'MANIFEST_SHA = "UNSEALED"', ('MANIFEST_SHA = "' + digest + '"').encode()))
print(json.dumps({"artifact_count_excluding_manifest": len(files), "artifact_count_including_manifest": len(files) + 1,
    "artifact_bytes_excluding_manifest": manifest["artifact_bytes"], "manifest_sha256": digest,
    "final_patch_sha256": sha256((OUT / "final-production.patch").read_bytes()).hexdigest(),
    "audit_sha256": sha256(auditor.read_bytes()).hexdigest()}, indent=2))
