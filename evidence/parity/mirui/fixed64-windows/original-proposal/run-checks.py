"""Capture only stdlib Python proposal checks, without executing Rust."""

import json
from pathlib import Path
import subprocess
import sys

OUT = Path(__file__).resolve().parent
CHECKS = OUT / "checks"
CHECKS.mkdir(parents=True, exist_ok=True)
results = []
for name in ["prepare.py", "verify-static.py"]:
    argv = [sys.executable, "-B", str(OUT / name)]
    result = subprocess.run(argv, cwd=OUT.parents[2], capture_output=True, check=False)
    stem = name.removesuffix(".py")
    (CHECKS / (stem + ".stdout.raw")).write_bytes(result.stdout)
    (CHECKS / (stem + ".stderr.raw")).write_bytes(result.stderr)
    record = {"argv": argv, "exit_code": result.returncode, "stdout_file": stem + ".stdout.raw", "stderr_file": stem + ".stderr.raw"}
    (CHECKS / (stem + ".run.json")).write_bytes((json.dumps(record, indent=2) + "\n").encode())
    results.append(record)
    if result.returncode:
        print(json.dumps(results, indent=2))
        sys.exit(result.returncode)
print(json.dumps(results, indent=2))
