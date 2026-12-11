"""Capture exact raw streams from our fixed metadata/Git/archive acquisition only."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/mygo-inventory-proposed"
CHECKS = OUT / "checks"
CHECKS.mkdir(exist_ok=True)
assert len(sys.argv) == 2 and sys.argv[1] in ("freeze", "tree", "archive")
stage = sys.argv[1]
script = OUT / "acquire-mygo.py"
raw = script.read_bytes()
paths = [CHECKS / ("acquisition-" + stage + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
assert not any(path.exists() for path in paths), "never overwrite raw acquisition evidence"
result = subprocess.run([sys.executable, "-B", str(script), stage], cwd=ROOT, capture_output=True, timeout=300)
entry = {"checked_at_utc": datetime.now(timezone.utc).isoformat(), "script": script.name,
    "script_bytes": len(raw), "script_sha256": sha256(raw).hexdigest(), "arguments": ["-B", script.name, stage],
    "exit_code": result.returncode, "upstream_executed": False}
for stream, path in zip(("stdout", "stderr"), paths):
    data = getattr(result, stream)
    path.write_bytes(data)
    entry.update({stream + "_path": path.relative_to(OUT).as_posix(), stream + "_bytes": len(data), stream + "_sha256": sha256(data).hexdigest()})
paths[2].write_bytes((json.dumps(entry, indent=2) + "\n").encode())
print(result.stdout.decode("utf-8", errors="replace"))
assert result.returncode == 0, result.stderr.decode("utf-8", errors="replace")
