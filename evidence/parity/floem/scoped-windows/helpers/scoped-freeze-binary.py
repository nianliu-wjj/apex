"""Future freeze from root's successful stable checks; does not build/run/Git."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checks", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    root = Path.cwd().resolve()
    checks, out = args.checks.resolve(), args.output.resolve()
    assert checks.is_relative_to(root) and out.is_relative_to(root)
    records = json.loads((checks / "checks.json").read_bytes())
    assert records and all(record["exit_code"] == 0 and record["source_unchanged"] for record in records)
    builds = [record for record in records if "build" in record["command"]
              and "--example" in record["command"] and "scoped_multi_view" in record["command"]]
    assert len(builds) == 1
    source = (checks / "source-after.json").read_bytes()
    assert source == (checks / "source-before.json").read_bytes()
    for name, expected in json.loads(source).items():
        assert sha((root / name).read_bytes()) == expected, name
    out.mkdir(parents=True, exist_ok=False)
    original = root / "target/debug/examples/scoped_multi_view.exe"
    frozen = out / original.name
    shutil.copyfile(original, frozen)
    data = frozen.read_bytes()
    assert data == original.read_bytes()
    (out / "source.json").write_bytes(source)
    identity = {"sha256": sha(data), "bytes": len(data), "source_snapshot_sha256": sha(source),
                "source_file_count": len(json.loads(source)), "build_command": builds[0]["command"],
                "build_exit_code": builds[0]["exit_code"],
                "win32_helper_sha256": sha((root / "scripts/check-native-view-windows.py").read_bytes()),
                "cargo_executed_by_freezer": False, "native_executed_by_freezer": False,
                "performance_acceptance": False, "physical_scanout_verified": False}
    (out / "binary.json").write_bytes((json.dumps(identity, indent=2) + "\n").encode())
    print(json.dumps(identity, indent=2))


if __name__ == "__main__":
    main()
