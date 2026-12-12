"""Freeze the exact successful release example and its stable build inputs."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert __debug__ and sys.platform == "win32" and len(sys.argv) == 3
CHECKS, OUT = (Path(name).resolve() for name in sys.argv[1:])
assert CHECKS.is_relative_to(ROOT) and OUT.is_relative_to(ROOT)
records = json.loads((CHECKS / "checks.json").read_bytes())
assert len(records) == 4 and all(row["exit_code"] == 0 and row["source_unchanged"] for row in records)
builds = [row for row in records if row["name"] == "native-release-build"]
assert len(builds) == 1 and builds[0]["command"] == ["cargo", "build", "--locked", "--offline", "-j1", "--release", "-p", "apex-runtime", "--example", "watermark"]
for row in records:
    assert sha256((CHECKS / (row["name"] + ".txt")).read_bytes()).hexdigest() == row["raw_sha256"]
source = (CHECKS / "source-after.json").read_bytes()
assert source == (CHECKS / "source-before.json").read_bytes()
names = subprocess.check_output(["rg", "--files", "crates", "src"], text=True).splitlines()
names = {name.replace("\\", "/") for name in names if Path(name).suffix in (".rs", ".wgsl", ".toml")}
mapping = json.loads(source)
assert set(mapping) == names | {"Cargo.toml", "Cargo.lock"} and len(mapping) == 677
for name, expected in mapping.items():
    assert sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
original = ROOT / "target/release/examples/watermark.exe"
OUT.mkdir(parents=True, exist_ok=False)
frozen = OUT / original.name
shutil.copyfile(original, frozen)
raw = frozen.read_bytes()
assert raw == original.read_bytes()
(OUT / "source.json").write_bytes(source)
record = {"bytes": len(raw), "sha256": sha256(raw).hexdigest(), "source_file_count": len(mapping),
          "source_snapshot_sha256": sha256(source).hexdigest(), "build_command": builds[0]["command"],
          "build_exit_code": builds[0]["exit_code"], "build_log_sha256": builds[0]["raw_sha256"],
          "head": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
          "dirty_worktree": bool(subprocess.check_output(["git", "status", "--porcelain"], text=True)),
          "windows_version": list(sys.getwindowsversion()), "performance_acceptance": False}
for stem in ("check-watermark-windows", "verify-watermark-native"):
    record[stem + "_sha256"] = sha256((ROOT / "target/reference/watermark-apex-native-proposed" / (stem + ".py")).read_bytes()).hexdigest()
(OUT / "binary.json").write_bytes((json.dumps(record, indent=2) + "\n").encode())
print(json.dumps(record, indent=2), flush=True)
