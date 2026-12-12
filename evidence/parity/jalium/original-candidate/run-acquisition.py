"""Capture one first official acquisition attempt without overwriting its streams."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
assert sys.argv[1:] in (["freeze"], ["tree"], ["archive"])
phase = sys.argv[1]
script = OUT / "acquire-jalium.py"
prefix = OUT / "checks" / ("acquisition-" + phase)
assert not Path(str(prefix) + ".json").exists()
command = [sys.executable, "-B", str(script), phase]
result = subprocess.run(command, cwd=ROOT, capture_output=True, timeout=600)
record = {"command": command, "script_sha256": sha256(script.read_bytes()).hexdigest(), "exit_code": result.returncode,
    "observed_at_utc": datetime.now(timezone.utc).isoformat(), "upstream_executed": False, "dotnet_executed": False,
    "network": phase != "freeze"}
prefix.parent.mkdir(exist_ok=True)
for stream in ("stdout", "stderr"):
    raw = getattr(result, stream)
    path = Path(str(prefix) + "." + stream + ".raw")
    assert not path.exists()
    path.write_bytes(raw)
    record.update({stream + "_bytes": len(raw), stream + "_sha256": sha256(raw).hexdigest()})
Path(str(prefix) + ".json").write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(result.stdout.decode("utf-8", "replace"))
if result.stderr:
    print(result.stderr.decode("utf-8", "replace"), file=sys.stderr)
sys.exit(result.returncode)
