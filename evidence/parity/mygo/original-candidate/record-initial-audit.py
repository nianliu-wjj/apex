"""Capture our first complete fixed-blob audit and inert extraction, preserving any failure."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/mygo-inventory-proposed"
script = OUT / "audit-mygo.py"
raw = script.read_bytes()
paths = [OUT / ("checks/whole-initial-write" + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
assert not any(path.exists() for path in paths)
result = subprocess.run([sys.executable, "-B", str(script), "--write", "--extract"], cwd=ROOT, capture_output=True, timeout=180)
record = {"script": script.name, "script_bytes": len(raw), "script_sha256": sha256(raw).hexdigest(),
    "arguments": ["-B", script.name, "--write", "--extract"], "exit_code": result.returncode,
    "upstream_executed": False, "cargo_executed": False, "go_executed": False}
for stream, path in zip(("stdout", "stderr"), paths):
    data = getattr(result, stream)
    path.write_bytes(data)
    record.update({stream + "_path": path.relative_to(OUT).as_posix(), stream + "_bytes": len(data), stream + "_sha256": sha256(data).hexdigest()})
paths[2].write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(result.stdout.decode("utf-8", errors="replace"))
assert result.returncode == 0, result.stderr.decode("utf-8", errors="replace")
