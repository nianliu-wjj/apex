"""Capture immutable target-owned scanner streams; never run upstream code."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/fluent-qt-inventory-proposed"
assert Path(__file__).resolve() == OUT / "record-checks.py"
assert len(sys.argv) >= 3
label, mode = sys.argv[1:3]
assert label and all(c.isascii() and (c.isalnum() or c == "-") for c in label)
scripts = {"prepare": "prepare-inventory.py", "prepare-review": "prepare-review.py", "finalize": "finalize-evidence.py", "whole": "audit-fluent-qt.py",
    "docs": "audit-fluent-qt-docs.py", "contracts": "audit-fluent-qt-contracts.py", "review": "audit-fluent-qt-review.py",
    "artifacts": "audit-fluent-qt-artifacts.py"}
assert mode in scripts
tail = sys.argv[3:]
assert all(value in ("--write", "--extract") for value in tail)
script = OUT / scripts[mode]
logs = OUT / "checks"
logs.mkdir(exist_ok=True)
paths = [logs / (label + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
assert all(not path.exists() for path in paths), "do not refresh original streams"
command = [sys.executable, "-B", str(script), *tail]
result = subprocess.run(command, cwd=ROOT, capture_output=True, timeout=240)
paths[0].write_bytes(result.stdout)
paths[1].write_bytes(result.stderr)
record = {"command": command, "script_sha256": sha256(script.read_bytes()).hexdigest(),
    "exit_code": result.returncode, "stdout_bytes": len(result.stdout), "stdout_sha256": sha256(result.stdout).hexdigest(),
    "stderr_bytes": len(result.stderr), "stderr_sha256": sha256(result.stderr).hexdigest(),
    "upstream_executed": False, "network": False}
paths[2].write_bytes((json.dumps(record, indent=2) + "\n").encode())
sys.stdout.buffer.write(result.stdout)
sys.stderr.buffer.write(result.stderr)
print(json.dumps(record, indent=2))
assert result.returncode == 0, "original failure streams retained"
