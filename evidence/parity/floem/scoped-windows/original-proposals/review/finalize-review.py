"""Finalize only this new target's patches, raw static checks and manifest."""

import ast
import difflib
import hashlib
import json
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ORIGINAL = HERE.parent / "floem-scoped-channel-proposed"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(path):
    return path.read_bytes().replace(b"\r\n", b"\n").decode("utf-8")


def patch(before, after):
    result = ""
    for name, source in after.items():
        old = before.get(name, "")
        if old != source:
            result += "".join(difflib.unified_diff(
                old.splitlines(keepends=True), source.splitlines(keepends=True),
                fromfile="a/" + name if name in before else "/dev/null", tofile="b/" + name,
            ))
    return result.encode("utf-8")


def main():
    assert not (HERE / "manifest.json").exists(), "frozen target must remain immutable"
    final = {
        item.relative_to(HERE / "candidate").as_posix(): canonical(item)
        for item in (HERE / "candidate").rglob("*.rs")
    }
    queued = {
        item.relative_to(ORIGINAL / "queued-cleanup").as_posix(): canonical(item)
        for item in (ORIGINAL / "queued-cleanup").rglob("*.rs")
    }
    fixed_queued = {name: final[name] for name in queued}
    base = {
        item.relative_to(HERE / "observed/current-source").as_posix(): canonical(item)
        for item in (HERE / "observed/current-source").rglob("*.rs")
    }
    (HERE / "queued-review.patch").write_bytes(patch(queued, fixed_queued))
    (HERE / "combined-production.patch").write_bytes(patch(base, final))
    (HERE / "review-source.json").write_bytes((json.dumps([
        {"path": name, "bytes": len(source.encode()), "lf_sha256": sha(source.encode())}
        for name, source in final.items()
    ], indent=2) + "\n").encode("utf-8"))
    checks = HERE / "checks"
    checks.mkdir(exist_ok=False)
    commands = [
        [sys.executable, "-B", str(HERE / "verify-review.py"), "--current-source", "base"],
        ["rg", "-n", "QueuedChannel|QueuedSender|QueuedSubscription|create_ext_action|create_signal_from_channel|update_signal_from_channel|on_frame_requester|sync_budgeted_at", "crates", "src", "-g", "*.rs"],
    ]
    records = []
    for number, argv in enumerate(commands, 1):
        started = datetime.now(timezone.utc).isoformat()
        result = subprocess.run(argv, cwd=ROOT, capture_output=True, check=False)
        prefix = f"{number:03d}"
        (checks / (prefix + ".stdout")).write_bytes(result.stdout)
        (checks / (prefix + ".stderr")).write_bytes(result.stderr)
        record = {"argv": argv, "cwd": str(ROOT), "started_utc": started,
                  "finished_utc": datetime.now(timezone.utc).isoformat(), "exit_code": result.returncode,
                  "stdout_sha256": sha(result.stdout), "stderr_sha256": sha(result.stderr)}
        (checks / (prefix + ".command.json")).write_bytes((json.dumps(record, indent=2) + "\n").encode())
        records.append(record)
        assert result.returncode == 0, record
    python_paths = sorted(HERE.glob("*.py"))
    for path in python_paths:
        ast.parse(path.read_text(encoding="utf-8"))
    (checks / "static-summary.json").write_bytes((json.dumps({
        "commands": records, "all_exit_zero": True, "python_ast_files": [path.name for path in python_paths],
        "rust_tests_executed": False, "cargo_executed": False, "native_executed": False,
    }, indent=2) + "\n").encode())
    artifacts = []
    for path in sorted(HERE.rglob("*")):
        if not path.is_file():
            continue
        data = path.read_bytes()
        artifacts.append({"path": path.relative_to(HERE).as_posix(), "bytes": len(data), "sha256": sha(data)})
    manifest = {"schema": 1, "scope": "target-only Floem scoped-channel static review and minimal fixes",
                "artifact_count": len(artifacts), "artifacts": artifacts, "original_candidate_modified": False,
                "production_modified": False, "cargo_executed": False, "native_executed": False,
                "full_floem_verified": False, "performance_verified": False}
    raw = (json.dumps(manifest, indent=2) + "\n").encode()
    with (HERE / "manifest.json").open("xb") as stream:
        stream.write(raw)
    print(json.dumps({"frozen": True, "artifacts": len(artifacts), "manifest_sha256": sha(raw),
                      "static_commands_exit": [item["exit_code"] for item in records],
                      "cargo_executed": False, "native_executed": False}, indent=2))


if __name__ == "__main__":
    main()
