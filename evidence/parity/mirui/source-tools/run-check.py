"""Capture local-only helper invocation with exact raw output and helper identity."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
name, script = sys.argv[1:3]
assert name and Path(name).name == name
path = (HERE / script).resolve()
assert path.parent == HERE and path.suffix == ".py"
assert path.name in {"prepare-review.py", "test-mirui.py", "verify-identity.py", "verify-artifacts.py"}
out = HERE / "checks" / name
out.mkdir()
before = path.read_bytes()
command = [sys.executable, "-B", str(path), *sys.argv[3:]]
result = subprocess.run(command, cwd=HERE.parents[2], capture_output=True, check=False)
(out / "stdout.raw").write_bytes(result.stdout)
(out / "stderr.raw").write_bytes(result.stderr)
(out / "command.json").write_text(json.dumps({"command": command, "exit_code": result.returncode,
    "helper_sha256_before": sha256(before).hexdigest(),
    "helper_sha256_after": sha256(path.read_bytes()).hexdigest(),
    "helper_unchanged": before == path.read_bytes(),
    "stdout_sha256": sha256(result.stdout).hexdigest(), "stderr_sha256": sha256(result.stderr).hexdigest()}, indent=2) + "\n", encoding="utf-8", newline="\n")
print(json.dumps({"check": name, "exit_code": result.returncode}))
raise SystemExit(result.returncode)
