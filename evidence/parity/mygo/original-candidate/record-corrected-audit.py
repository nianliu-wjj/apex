"""Record distinct corrected whole-audit write/default runs without replacing failures."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/mygo-inventory-proposed"
script = OUT / "audit-mygo.py"
for name, extra in (("whole-media-corrected-write", ["--write"]), ("whole-read-only", [])):
    stem = OUT / "checks" / name
    paths = [Path(str(stem) + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
    assert not any(path.exists() for path in paths)
    data = script.read_bytes()
    result = subprocess.run([sys.executable, "-B", str(script), *extra], cwd=ROOT, capture_output=True, timeout=240)
    record = {"script": script.name, "script_bytes": len(data), "script_sha256": sha256(data).hexdigest(),
        "arguments": ["-B", script.name, *extra], "exit_code": result.returncode,
        "upstream_executed": False, "cargo_executed": False, "go_executed": False}
    for stream, path in zip(("stdout", "stderr"), paths):
        raw = getattr(result, stream)
        path.write_bytes(raw)
        record.update({stream + "_path": path.relative_to(OUT).as_posix(), stream + "_bytes": len(raw), stream + "_sha256": sha256(raw).hexdigest()})
    paths[2].write_bytes((json.dumps(record, indent=2) + "\n").encode())
    print(result.stdout.decode("utf-8", errors="replace"))
    assert result.returncode == 0, result.stderr.decode("utf-8", errors="replace")
