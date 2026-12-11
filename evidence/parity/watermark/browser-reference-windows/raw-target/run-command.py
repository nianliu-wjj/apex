"""Preserve exact commands and raw output for the isolated browser candidate."""
from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import sys
import traceback

ROOT = Path(__file__).resolve().parent
label, *command = sys.argv[1:]
assert label and all(c.isalnum() or c in "-_" for c in label)
assert command
cwd = ROOT
if command[0] == "--cwd":
    cwd = Path(command[1]).resolve()
    command = command[2:]
    assert command
folder = ROOT / "checks" / label
folder.mkdir(parents=True, exist_ok=False)
started = datetime.now(timezone.utc).isoformat()
with (folder / "stdout.log").open("xb") as stdout, (folder / "stderr.log").open("xb") as stderr:
    try:
        result = subprocess.run(command, cwd=cwd, stdout=stdout, stderr=stderr)
        exit_code = result.returncode
    except OSError:
        stderr.write(traceback.format_exc().encode("utf-8"))
        exit_code = 127
record = {"command": command, "cwd": str(cwd), "started_utc": started,
          "finished_utc": datetime.now(timezone.utc).isoformat(), "exit_code": exit_code}
(folder / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
(folder / "exit.txt").write_text(str(exit_code) + "\n", encoding="ascii")
print(json.dumps(record))
raise SystemExit(exit_code)
