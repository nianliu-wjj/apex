"""Capture first actual default artifact verification outside its own lock membership."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[3]
out = root / "target/reference/viva-inventory-proposed"
assert Path(__file__).resolve() == out / "capture-artifact-check.py"
record_path = out / "checks/artifact-verification.json"
assert not record_path.exists()
script = out / "audit-viva-artifacts.py"
raw = script.read_bytes()
result = subprocess.run([sys.executable, "-B", str(script)], cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=90)
entries = {}
for name, data in (("stdout", result.stdout), ("stderr", result.stderr)):
    destination = out / ("checks/artifact-verification." + name + ".raw")
    assert not destination.exists()
    destination.write_bytes(data)
    entries[name + "_path"] = destination.relative_to(out).as_posix()
    entries[name + "_bytes"] = len(data)
    entries[name + "_sha256"] = sha256(data).hexdigest()
assert raw == script.read_bytes()
record = {"created_at_utc": datetime.now(timezone.utc).isoformat(), "command": [sys.executable, "-B", str(script)],
    "cwd": str(root), "script_sha256": sha256(raw).hexdigest(), "exit_code": result.returncode, **entries,
    "self_reference_policy": "these three final verifier record/log members are excluded from artifact-lock; helper and verifier are locked",
    "function_denominator": "not_established", "full_parity": "not_verified"}
record_path.write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(result.stdout.decode(), end="")
assert result.returncode == 0, "preserve failure logs; do not replace record"
