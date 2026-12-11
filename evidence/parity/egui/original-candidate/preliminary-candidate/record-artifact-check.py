"""Save only final self-excluded artifact verification streams, without changing locked members."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
script = OUT / "audit-egui-artifacts.py"
raw = script.read_bytes()
result = subprocess.run([sys.executable, "-B", str(script)], cwd=ROOT, capture_output=True, check=False)
record = {"script": script.name, "script_bytes": len(raw), "script_sha256": sha256(raw).hexdigest(),
    "arguments": ["-B", script.name], "exit_code": result.returncode}
for stream in ("stdout", "stderr"):
    data = getattr(result, stream)
    name = "checks/artifact-verification." + stream + ".raw"
    path = OUT / name
    assert not path.exists(), "never overwrite original artifact raw verification"
    path.write_bytes(data)
    record.update({stream + "_path": name, stream + "_bytes": len(data), stream + "_sha256": sha256(data).hexdigest()})
destination = OUT / "checks/artifact-verification.json"
assert not destination.exists()
destination.write_bytes((json.dumps(record, ensure_ascii=False, indent=2) + "\n").encode())
assert result.returncode == 0, result.stderr.decode("utf-8", errors="replace")
print(result.stdout.decode("utf-8"))
