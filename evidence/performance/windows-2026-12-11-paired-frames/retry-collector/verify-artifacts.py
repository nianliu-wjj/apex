"""Read-only verification of the frozen proposal files, not performance validation."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
manifest = json.loads((HERE / "manifest.json").read_bytes())
failures = []
for name, expected in manifest["files"].items():
    path = (HERE / name).resolve()
    if not path.is_relative_to(HERE) or not path.is_file():
        failures.append(name)
        continue
    actual = {"bytes": path.stat().st_size, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
    if actual != expected:
        failures.append(name)
actual_names = {str(path.relative_to(HERE)).replace("\\", "/") for path in HERE.rglob("*")
                if path.is_file() and path != HERE / "manifest.json"}
if actual_names != set(manifest["files"]):
    failures.append("artifact set differs")
print(json.dumps({"files": len(manifest["files"]), "failures": failures,
                  "native_or_performance_acceptance": None}, indent=2))
raise SystemExit(1 if failures else 0)
