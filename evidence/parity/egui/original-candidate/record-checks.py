"""Run only our offline inventory/review scripts, retaining exact stdout/stderr bytes."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/egui-inventory-proposed"
CHECKS = OUT / "checks"
CHECKS.mkdir(exist_ok=True)

def immutable(name, raw):
    path = CHECKS / name
    assert not path.exists(), f"preserve previous raw check: {name}"
    path.write_bytes(raw)

def run(script, name, extra=()):
    path = OUT / script
    raw = path.read_bytes()
    command = [sys.executable, "-B", str(path), *extra]
    result = subprocess.run(command, cwd=ROOT, capture_output=True, check=False)
    entry = {"script": script, "script_bytes": len(raw), "script_sha256": sha256(raw).hexdigest(),
        "arguments": ["-B", script, *extra], "exit_code": result.returncode}
    for stream in ("stdout", "stderr"):
        data = getattr(result, stream)
        name_path = f"{name}.{stream}.raw"
        immutable(name_path, data)
        entry.update({stream + "_path": "checks/" + name_path,
            stream + "_bytes": len(data), stream + "_sha256": sha256(data).hexdigest()})
    immutable(name + ".json", (json.dumps(entry, ensure_ascii=False, indent=2) + "\n").encode())
    assert result.returncode == 0, (name, result.stderr.decode("utf-8", errors="replace"))
    print(json.dumps({"check": name, "exit_code": result.returncode, "stdout_bytes": len(result.stdout)}))
    return entry

assert not (OUT / "source-review.json").exists(), "this captures only the initial raw dirty source snapshot"
run("audit-egui-review.py", "source-review-initial-capture", ("--write",))
checks = [run(script, name) for script, name in [
    ("audit-egui.py", "whole-repository-readonly"),
    ("audit-egui-library.py", "published-crate-readonly"),
    ("audit-egui-review.py", "source-review-readonly")]]
immutable("verification.json", (json.dumps({"created_at_utc": datetime.now(timezone.utc).isoformat(),
    "checks": checks, "upstream_executed": False, "cargo_executed": False, "native_executed": False,
    "full_parity": "not_verified"}, ensure_ascii=False, indent=2) + "\n").encode())
