"""Run one authorized check and preserve separate raw output, exit and source identity."""

from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]


def identity(name):
    data = (ROOT / name).read_bytes()
    return {"path": name, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(),
            "lf_sha256": hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()}


def sources():
    names = subprocess.check_output(["rg", "--files", "crates"], cwd=ROOT, text=True).splitlines()
    endings = {".rs", ".toml", ".wgsl", ".metal", ".mm", ".cc", ".h", ".json", ".ttf", ".otf"}
    names = sorted(name.replace("\\", "/") for name in names if Path(name).suffix in endings)
    return [identity(name) for name in ["Cargo.toml", "Cargo.lock", *names]]


label, *command = sys.argv[1:]
assert label and all(character.isalnum() or character in "-_" for character in label)
assert command, "explicit command required"
folder = HERE / "checks" / label
folder.mkdir(parents=True, exist_ok=False)
before = sources()
started = datetime.now(timezone.utc).isoformat()
with (folder / "stdout.log").open("xb") as stdout, (folder / "stderr.log").open("xb") as stderr:
    result = subprocess.run(command, cwd=ROOT, stdout=stdout, stderr=stderr)
after = sources()
changed = before != after
record = {"command": command, "cwd": str(ROOT), "started_utc": started,
          "finished_utc": datetime.now(timezone.utc).isoformat(), "exit_code": result.returncode,
          "source_changed": changed, "source_before": before, "source_after": after}
(folder / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
(folder / "exit.txt").write_text(str(result.returncode) + "\n", encoding="ascii")
print(json.dumps({"label": label, "command": command, "exit_code": result.returncode,
                  "source_changed": changed, "folder": folder.relative_to(ROOT).as_posix()}))
raise SystemExit(result.returncode if result.returncode else (0 if not changed or command[:2] == ["cargo", "fmt"] else 1))
