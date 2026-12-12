"""Run a local auditor once and preserve exact streams, even on failure."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
assert len(sys.argv) >= 3
stem, script_name, *arguments = sys.argv[1:]
assert "/" not in stem and "\\" not in stem and "/" not in script_name and "\\" not in script_name
script = OUT / script_name
prefix = OUT / "checks" / stem
assert not Path(str(prefix) + ".json").exists(), "never overwrite old check evidence"
command = [sys.executable, "-B", str(script), *arguments]
script_raw = script.read_bytes()
result = subprocess.run(command, cwd=ROOT, capture_output=True, timeout=600)
record = {"command": command, "script": script_name, "script_sha256": sha256(script_raw).hexdigest(), "exit_code": result.returncode,
    "observed_at_utc": datetime.now(timezone.utc).isoformat(), "upstream_executed": False, "dotnet_executed": False,
    "network": script_name.startswith("acquire-")}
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
