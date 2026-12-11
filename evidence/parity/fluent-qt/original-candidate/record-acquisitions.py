"""Record distinct immutable acquisition streams; freeze is local, tree/archive require coordination."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
assert len(sys.argv) == 2 and sys.argv[1] in ("freeze", "tree", "archive")
mode = sys.argv[1]
script = OUT / "acquire-fluent-qt.py"
stem = OUT / "checks" / ("acquisition-" + mode)
paths = [Path(str(stem) + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
assert not any(path.exists() for path in paths), "preserve earlier acquisition failure; use a distinct later recorder"
stem.parent.mkdir(exist_ok=True)
raw = script.read_bytes()
result = subprocess.run([sys.executable, "-B", str(script), mode], cwd=ROOT, capture_output=True, timeout=240)
record = {"script": script.name, "script_bytes": len(raw), "script_sha256": sha256(raw).hexdigest(),
    "arguments": ["-B", script.name, mode], "exit_code": result.returncode,
    "network_executed": mode != "freeze", "upstream_executed": False, "cmake_executed": False, "qt_executed": False}
for stream, path in zip(("stdout", "stderr"), paths):
    data = getattr(result, stream)
    path.write_bytes(data)
    record.update({stream + "_path": path.relative_to(OUT).as_posix(), stream + "_bytes": len(data), stream + "_sha256": sha256(data).hexdigest()})
paths[2].write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(result.stdout.decode("utf-8", errors="replace"))
assert result.returncode == 0, result.stderr.decode("utf-8", errors="replace")
