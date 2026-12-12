"""Capture a new unmodified native run with exact outer streams and build guards."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert __debug__ and sys.platform == "win32" and len(sys.argv) == 2 and sys.argv[1].isdigit()
round_id = int(sys.argv[1])
assert round_id >= 2
PROPOSAL = ROOT / "target/reference/watermark-apex-native-proposed"
FROZEN = ROOT / "target/reference/watermark-apex-native-frozen-001"
source = json.loads((FROZEN / "source.json").read_bytes())
binary = json.loads((FROZEN / "binary.json").read_bytes())
assert binary["source_snapshot_sha256"] == sha256((FROZEN / "source.json").read_bytes()).hexdigest()
assert binary["source_file_count"] == len(source) == 677
manifest_raw = (PROPOSAL / "candidate-manifest.json").read_bytes()
assert sha256(manifest_raw).hexdigest() == "bc35f1c979f8bf09b97b554b3b92aa636a0250456259d7d6dc9ef30b4b17bdd3"
manifest = json.loads(manifest_raw)
assert len(manifest["artifacts"]) == manifest["artifact_count"] == 11
for row in manifest["artifacts"]:
    raw = (PROPOSAL / row["path"]).read_bytes()
    assert len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"]
for name, expected in source.items():
    assert sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
exe = FROZEN / "watermark.exe"
assert sha256(exe.read_bytes()).hexdigest() == binary["sha256"]
OUT = ROOT / f"target/reference/watermark-apex-native-checks/collection-{round_id:03d}"
OUT.mkdir(exist_ok=False)
capture = ROOT / f"target/reference/watermark-apex-native-checks/native-{round_id:03d}"
command = [sys.executable, "-B", str(PROPOSAL / "check-watermark-windows.py"), str(exe), str(capture)]
with (OUT / "stdout.raw").open("xb") as stdout, (OUT / "stderr.raw").open("xb") as stderr:
    result = subprocess.run(command, cwd=ROOT, stdout=stdout, stderr=stderr)
unchanged = all(sha256((ROOT / name).read_bytes()).hexdigest() == expected for name, expected in source.items())
record = {"command": command, "exit_code": result.returncode, "source_unchanged": unchanged,
          "proposal_manifest_sha256": sha256(manifest_raw).hexdigest(),
          "executable_unchanged": sha256(exe.read_bytes()).hexdigest() == binary["sha256"]}
for stream in ("stdout", "stderr"):
    raw = (OUT / (stream + ".raw")).read_bytes()
    record[stream + "_sha256"] = sha256(raw).hexdigest()
(OUT / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
print(json.dumps(record), flush=True)
print((OUT / "stdout.raw").read_text(encoding="utf-8"), end="", flush=True)
assert unchanged and record["executable_unchanged"]
sys.exit(result.returncode)
