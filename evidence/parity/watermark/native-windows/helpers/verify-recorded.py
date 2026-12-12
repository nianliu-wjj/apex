"""Preserve the original read-only verifier's result, including exact pixel failures."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert __debug__ and len(sys.argv) == 2 and sys.argv[1].isdigit()
round_id = int(sys.argv[1])
capture = ROOT / f"target/reference/watermark-apex-native-checks/native-{round_id:03d}"
OUT = ROOT / f"target/reference/watermark-apex-native-checks/verification-{round_id:03d}"
OUT.mkdir(exist_ok=False)
manifest_sha = sha256((capture / "manifest.json").read_bytes()).hexdigest()
script = ROOT / "target/reference/watermark-apex-native-proposed/verify-watermark-native.py"
command = [sys.executable, "-B", str(script), "--capture", str(capture), "--manifest-sha256", manifest_sha]
result = subprocess.run(command, cwd=ROOT, capture_output=True)
record = {"command": command, "exit_code": result.returncode, "script_sha256": sha256(script.read_bytes()).hexdigest(),
          "manifest_sha256": manifest_sha}
for stream in ("stdout", "stderr"):
    raw = getattr(result, stream)
    (OUT / (stream + ".raw")).write_bytes(raw)
    record[stream + "_sha256"] = sha256(raw).hexdigest()
(OUT / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
print(json.dumps(record), flush=True)
report = json.loads(result.stdout)
print(json.dumps({"passed": report["passed"], "failure": report.get("failure"), "native": report.get("native")}, ensure_ascii=True), flush=True)
assert not result.stderr
if round_id == 2:
    assert report["native"]["integrity_passed"] and report["native"]["native_cases_valid"]
sys.exit(result.returncode)
