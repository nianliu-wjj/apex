"""Freeze only the example built by the successful stable-source check round."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert len(sys.argv) == 2 and sys.argv[1].isdigit()
round_number = int(sys.argv[1])
CHECKS = ROOT / f"target/reference/cpui-fluent-binding-checks/round-{round_number:03d}"
records = json.loads((CHECKS / "checks.json").read_bytes())
assert len(records) == 4 and all(row["exit_code"] == 0 and row["source_unchanged"] for row in records)
source = (CHECKS / "source-after.json").read_bytes()
assert source == (CHECKS / "source-before.json").read_bytes()
for name, expected in json.loads(source).items():
    assert sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
EXE = ROOT / "target/debug/examples/fluent_view.exe"
OUT = ROOT / f"target/reference/windows-2026-12-11-fluent-binding-v{round_number}"
OUT.mkdir(exist_ok=False)
shutil.copyfile(EXE, OUT / EXE.name)
data = (OUT / EXE.name).read_bytes()
assert data == EXE.read_bytes()
(OUT / "source.json").write_bytes(source)
record = {"sha256": sha256(data).hexdigest(), "bytes": len(data),
          "source_snapshot_sha256": sha256(source).hexdigest(), "source_file_count": len(json.loads(source)),
          "head": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
          "dirty_worktree": bool(subprocess.check_output(["git", "status", "--porcelain"], text=True)),
          "build_command": records[2]["command"], "build_exit_code": records[2]["exit_code"],
          "windows_version": list(sys.getwindowsversion()),
          "processor_identifier": os.environ.get("PROCESSOR_IDENTIFIER"),
          "release_size_acceptance": False}
(OUT / "binary.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
print(json.dumps(record, indent=2), flush=True)
