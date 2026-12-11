"""Capture actual read-only Viva inventory/review stdout and stderr, once."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[3]
out = root / "target/reference/viva-inventory-proposed"
assert Path(__file__).resolve() == out / "run-candidate-checks.py"
record_path = out / "checks/verification.json"
assert not record_path.exists(), "do not overwrite original check records"
entries = []
for name in ("audit-viva.py", "audit-viva-review.py"):
    script = out / name
    raw = script.read_bytes()
    command = [sys.executable, "-B", str(script)]
    result = subprocess.run(command, cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=180)
    stdout_path, stderr_path = "checks/" + name + ".stdout.raw", "checks/" + name + ".stderr.raw"
    for path, data in ((stdout_path, result.stdout), (stderr_path, result.stderr)):
        destination = out / path
        assert not destination.exists(), "do not overwrite raw logs"
        destination.write_bytes(data)
    entries.append({"command": command, "cwd": str(root), "script": name,
        "script_bytes": len(raw), "script_sha256": sha256(raw).hexdigest(),
        "script_canonical_lf_sha256": sha256(raw.replace(b"\r\n", b"\n")).hexdigest(),
        "exit_code": result.returncode, "stdout_path": stdout_path, "stdout_bytes": len(result.stdout),
        "stdout_sha256": sha256(result.stdout).hexdigest(), "stderr_path": stderr_path,
        "stderr_bytes": len(result.stderr), "stderr_sha256": sha256(result.stderr).hexdigest()})
    assert script.read_bytes() == raw, "verifier changed during check"
record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "checks": entries,
    "status": "read_only_identity_checks_only", "upstream_executed": False,
    "cargo_executed": False, "go_executed": False, "native_executed": False, "full_parity": "not_verified"}
record_path.write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(json.dumps({"checks": [{"script": entry["script"], "exit_code": entry["exit_code"], "stdout_sha256": entry["stdout_sha256"]} for entry in entries],
    "verification_record_sha256": sha256(record_path.read_bytes()).hexdigest()}, indent=2))
assert all(entry["exit_code"] == 0 for entry in entries), "preserved a failed immutable check; investigate without replacing logs"
