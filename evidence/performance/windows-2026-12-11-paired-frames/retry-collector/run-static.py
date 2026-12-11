"""Only AST, CLI help and pure mocked self-tests; no Cargo/native process/download."""
import ast
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
output = HERE / sys.argv[1]
if output.parent != HERE or output.exists():
    raise SystemExit("provide a fresh single-level check directory")
output.mkdir()
commands = [
    ("ast", [sys.executable, "-B", "-c", "import ast,pathlib; p=pathlib.Path(r'target/reference/paired-cadence-retry-proposed'); files=sorted(p.glob('*.py')); [ast.parse(f.read_text(encoding='utf-8'),filename=str(f)) for f in files]; print('PASS AST',len(files),'Python files')"]),
    ("self-tests", [sys.executable, "-B", str(HERE / "test-paired.py")]),
    ("collector-help", [sys.executable, "-B", str(HERE / "collect-paired.py"), "--help"]),
    ("frozen-help", [sys.executable, "-B", str(HERE / "verify-frozen.py"), "--help"]),
]
records = []
for name, command in commands:
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (output / f"{name}.txt").write_bytes(result.stdout)
    records.append({"name": name, "command": command, "exit_code": result.returncode,
                    "raw_sha256": hashlib.sha256(result.stdout).hexdigest()})
(output / "checks.json").write_text(json.dumps(records, indent=2) + "\n", encoding="utf-8", newline="\n")
print(json.dumps(records, indent=2))
raise SystemExit(0 if all(row["exit_code"] == 0 for row in records) else 1)
