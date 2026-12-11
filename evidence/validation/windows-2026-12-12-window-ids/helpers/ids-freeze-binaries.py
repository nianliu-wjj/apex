"""Freeze the two examples only after a successful stable-source check round."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert sys.platform == "win32" and __debug__
assert len(sys.argv) == 2 and sys.argv[1].isdigit()
CHECKS = ROOT / f"target/reference/runtime-window-ids-checks/round-{int(sys.argv[1]):03d}"
records = json.loads((CHECKS / "checks.json").read_bytes())
assert len(records) == 7 and all(row["exit_code"] == 0 and row["source_unchanged"] for row in records)
source = (CHECKS / "source-after.json").read_bytes()
assert source == (CHECKS / "source-before.json").read_bytes()
for name, expected in json.loads(source).items():
    assert sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
OUT = ROOT / "target/reference/windows-2026-12-12-window-ids"
OUT.mkdir(exist_ok=False)
binaries = {}
for name in ("multi_view", "multi_view_failure"):
    original = ROOT / f"target/debug/examples/{name}.exe"
    frozen = OUT / original.name
    shutil.copyfile(original, frozen)
    data = frozen.read_bytes()
    assert data == original.read_bytes()
    binaries[name] = {"sha256": sha256(data).hexdigest(), "bytes": len(data)}
(OUT / "source.json").write_bytes(source)
record = {"binaries": binaries, "source_snapshot_sha256": sha256(source).hexdigest(),
          "source_file_count": len(json.loads(source)),
          "head": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
          "dirty_worktree": bool(subprocess.check_output(["git", "status", "--porcelain"], text=True)),
          "build_command": records[4]["command"], "build_exit_code": records[4]["exit_code"],
          "windows_version": list(sys.getwindowsversion()),
          "processor_identifier": os.environ.get("PROCESSOR_IDENTIFIER"),
          "release_size_acceptance": False}
(OUT / "binary.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
print(json.dumps(record, indent=2), flush=True)
