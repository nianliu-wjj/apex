"""Capture the exact future acquisition command/output; runs no Cargo or upstream code."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
name, *arguments = sys.argv[1:]
output = HERE / "checks" / name
if not name or output.parent != HERE / "checks" or output.exists():
    raise SystemExit("provide a fresh one-level check name")
output.mkdir(parents=True)
script = HERE / "acquire-mirui.py"
before = hashlib.sha256(script.read_bytes()).hexdigest()
command = [sys.executable, "-B", str(script), *arguments]
result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
(output / "output.raw.txt").write_bytes(result.stdout)
record = {"command": command, "exit_code": result.returncode, "source_before_sha256": before,
          "source_after_sha256": hashlib.sha256(script.read_bytes()).hexdigest(),
          "raw_output_bytes": len(result.stdout), "raw_output_sha256": hashlib.sha256(result.stdout).hexdigest()}
(output / "check.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8", newline="\n")
print(json.dumps(record, indent=2))
raise SystemExit(result.returncode)
