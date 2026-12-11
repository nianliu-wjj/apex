"""Read the existing release/check identities; never build or refresh a snapshot."""
import hashlib
import importlib.util
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[3]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def file_identity(path):
    return {"bytes": path.stat().st_size, "sha256": digest(path)}


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def load_measure(root=ROOT):
    # Reuse the repository's test collector loader, without invoking unittest.main.
    return load_module("paired_existing_test_collect", root / "scripts/test_measure_winc_windows.py").measure


def load_analyzer(root=ROOT):
    return load_module("paired_existing_frame_analyzer", root / "scripts/analyze-benchmark-frames.py")


def snapshot(directory):
    before = (directory / "source-before.json").read_bytes()
    require(before == (directory / "source-after.json").read_bytes(), f"{directory}: source snapshots differ")
    result = json.loads(before)
    require(isinstance(result, dict) and result, "empty or unsupported source manifest")
    for name, sha in result.items():
        relative = Path(name)
        require(not relative.is_absolute() and ".." not in relative.parts, f"unsafe source path {name}")
        require(isinstance(sha, str) and re.fullmatch(r"[0-9a-f]{64}", sha), f"invalid source hash {name}")
    return result


def current_source(expected, root=ROOT, *, require_match=True):
    actual = {}
    for name in expected:
        path = (root / name).resolve()
        require(path.is_relative_to(root.resolve()), f"source escaped workspace: {name}")
        actual[name] = digest(path)
    if require_match:
        require(actual == expected, "current source differs from the frozen release snapshot")
    return actual


def frozen_identity(directory, regression, root=ROOT):
    directory, regression = directory.resolve(), regression.resolve()
    build = json.loads((directory / "build-identity.json").read_bytes())
    command = build["command"]
    require(build["exit_code"] == 0 and build["source_unchanged"] is True, "release build failed or changed source")
    require(command[:2] == ["cargo", "build"] and "--release" in command
            and "apex-workbench" in command, "identity is not a workbench release build")
    require(digest(directory / "build.txt") == build["build_sha256"], "release build raw log hash differs")
    expected = snapshot(directory)
    require(build["source_count"] == len(expected), "release source count differs from its manifest")
    require(snapshot(regression) == expected, "regression and release source identities differ")
    checks = json.loads((regression / "checks.json").read_bytes())
    required = {"workbench-tests", "workbench-clippy", "owned-format", "analyzer-self-test"}
    require(isinstance(checks, list) and {row["name"] for row in checks} == required
            and len(checks) == len(required), "missing or duplicate release regression checks")
    for row in checks:
        require(row["exit_code"] == 0 and row["source_unchanged"] is True, f"failed check {row['name']}")
        require(digest(regression / f"{row['name']}.txt") == row["raw_sha256"], f"raw check changed: {row['name']}")
    executable = (root / build["binary"]["path"]).resolve()
    require(executable.is_relative_to(directory), "recorded executable is outside the frozen directory")
    require(file_identity(executable) == {key: build["binary"][key] for key in ("bytes", "sha256")},
            "frozen executable bytes/hash differ")
    files = [directory / name for name in ("build-identity.json", "build.txt", "source-before.json", "source-after.json")]
    files += [regression / name for name in ("checks.json", "source-before.json", "source-after.json")]
    files += [regression / f"{row['name']}.txt" for row in checks]
    record = {"build": build, "regression_checks": checks, "source_count": len(expected),
              "executable": str(executable), "frozen_directory": str(directory), "regression_directory": str(regression),
              "files": {str(path): file_identity(path) for path in files}}
    return record, expected
