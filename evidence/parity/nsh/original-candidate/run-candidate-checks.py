"""Run only the two local read-only NSH audits and preserve exact output bytes.

The explicit --generate-inventory option rebuilds deterministic target inventory
first. It never refreshes the immutable Apex source review or executes upstream.
"""
import argparse
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/nsh-inventory-proposed"
assert Path(__file__).resolve() == OUT / "run-candidate-checks.py"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--generate-inventory", action="store_true")
args = parser.parse_args()
records = []
commands = []
if args.generate_inventory:
    commands.append(("audit-generate", "audit-nsh.py", ["--write"]))
commands.extend([("audit-fixed", "audit-nsh.py", []), ("audit-review", "audit-nsh-review.py", [])])
for label, script, flags in commands:
    command = [sys.executable, "-B", str(OUT / script), *flags]
    completed = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    for stream, data in (("stdout", completed.stdout), ("stderr", completed.stderr)):
        destination = OUT / f"{label}-{stream}.txt"
        assert not destination.exists(), "do not overwrite original validation logs"
        destination.write_bytes(data)
    record = {"command": command, "exit_code": completed.returncode,
        "stdout_file": f"{label}-stdout.txt", "stdout_sha256": sha256(completed.stdout).hexdigest(),
        "stderr_file": f"{label}-stderr.txt", "stderr_sha256": sha256(completed.stderr).hexdigest()}
    records.append(record)
    print(json.dumps(record), flush=True)
    if completed.returncode:
        break
record = {"checked_at_utc": datetime.now(timezone.utc).isoformat(), "commands": records,
    "upstream_executed": False, "cargo_executed": False, "native_executed": False,
    "full_parity": "not_verified"}
destination = OUT / "verification.json"
assert not destination.exists(), "do not overwrite original verification record"
destination.write_bytes((json.dumps(record, indent=2) + "\n").encode())
assert all(row["exit_code"] == 0 for row in records), "candidate audit failed; original logs retained"
