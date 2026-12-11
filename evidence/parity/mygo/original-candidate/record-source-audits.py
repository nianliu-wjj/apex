"""Preserve immutable MyGo docs and Apex dirty source review write/default streams."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent
for script_name, label in (("audit-mygo-docs.py", "documentation"), ("audit-mygo-review.py", "source-review")):
    script = OUT / script_name
    for mode, extra in (("initial-write", ["--write"]), ("read-only", [])):
        stem = OUT / "checks" / (label + "-" + mode)
        paths = [Path(str(stem) + suffix) for suffix in (".stdout.raw", ".stderr.raw", ".json")]
        assert not any(path.exists() for path in paths)
        raw = script.read_bytes()
        result = subprocess.run([sys.executable, "-B", str(script), *extra], cwd=ROOT, capture_output=True, timeout=120)
        record = {"script": script_name, "script_sha256": sha256(raw).hexdigest(), "script_bytes": len(raw),
            "arguments": ["-B", script_name, *extra], "exit_code": result.returncode,
            "upstream_executed": False, "cargo_executed": False, "native_executed": False}
        for stream, path in zip(("stdout", "stderr"), paths):
            data = getattr(result, stream)
            path.write_bytes(data)
            record.update({stream + "_path": path.relative_to(OUT).as_posix(), stream + "_bytes": len(data), stream + "_sha256": sha256(data).hexdigest()})
        paths[2].write_bytes((json.dumps(record, indent=2) + "\n").encode())
        print(result.stdout.decode("utf-8", errors="replace"))
        assert result.returncode == 0, result.stderr.decode("utf-8", errors="replace")
