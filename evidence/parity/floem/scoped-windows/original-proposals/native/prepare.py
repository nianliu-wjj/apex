"""Prepare/freeze this new target; owned rustfmt and Python fixtures only."""

import ast
import difflib
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from datetime import datetime, timezone

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REVIEW = HERE.parent / "floem-scoped-review-proposed"
REVIEW_SHA = "1b7eca956f143f8432ef3637b4fb5e69d617697bb8e685fc6dfb704dffdb151c"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def write(name, data):
    path = HERE / name
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as stream:
        stream.write(data if isinstance(data, bytes) else data.encode())


def main():
    assert not (HERE / "manifest.json").exists(), "already frozen"
    raw_review = (REVIEW / "manifest.json").read_bytes()
    assert sha(raw_review) == REVIEW_SHA
    review = json.loads(raw_review)
    assert {item["path"] for item in review["artifacts"]} | {"manifest.json"} == {
        path.relative_to(REVIEW).as_posix() for path in REVIEW.rglob("*") if path.is_file()
    }
    for item in review["artifacts"]:
        data = (REVIEW / item["path"]).read_bytes()
        assert len(data) == item["bytes"] and sha(data) == item["sha256"]
    write("observed/review-manifest.json", raw_review)
    commands = [
        ["rustfmt", "--edition", "2024", str(HERE / "scoped_multi_view.rs")],
        [sys.executable, "-B", str(HERE / "static-tests.py")],
    ]
    records = []
    for index, argv in enumerate(commands, 1):
        started = datetime.now(timezone.utc).isoformat()
        result = subprocess.run(argv, cwd=ROOT, capture_output=True, check=False)
        prefix = f"checks/{index:03d}"
        write(prefix + ".stdout", result.stdout)
        write(prefix + ".stderr", result.stderr)
        record = {"argv": argv, "started_utc": started, "finished_utc": datetime.now(timezone.utc).isoformat(),
                  "exit_code": result.returncode, "stdout_sha256": sha(result.stdout), "stderr_sha256": sha(result.stderr)}
        write(prefix + ".command.json", json.dumps(record, indent=2) + "\n")
        records.append(record)
        assert result.returncode == 0, record
    python_paths = sorted(HERE.glob("*.py"))
    for path in python_paths:
        ast.parse(path.read_text(encoding="utf-8"))
    source_path = "crates/apex-runtime/examples/scoped_multi_view.rs"
    assert not (ROOT / source_path).exists(), "existing production example must not be overwritten"
    source = (HERE / "scoped_multi_view.rs").read_bytes().replace(b"\r\n", b"\n")
    write("candidate/" + source_path, source)
    patch = "".join(difflib.unified_diff([], source.decode().splitlines(keepends=True), fromfile="/dev/null", tofile="b/" + source_path))
    write("changes.patch", patch)
    identities = []
    for name in ["crates/apex-runtime/src/desktop.rs", "crates/apex-runtime/src/view.rs",
                 "crates/apex-runtime/src/lib.rs", "crates/apex-runtime/Cargo.toml",
                 "crates/apex-reactive/src/owner.rs", "scripts/check-native-view-windows.py",
                 "crates/apex-app/examples/fluent_multi_view.rs"]:
        data = (ROOT / name).read_bytes()
        identities.append({"path": name, "bytes": len(data), "sha256": sha(data),
                           "lf_sha256": sha(data.replace(b"\r\n", b"\n"))})
    write("api-source.json", json.dumps({"current_source_observations": identities,
          "proposed_review_manifest_sha256": REVIEW_SHA, "production_review_application_asserted": False,
          "example_path": source_path, "example_bytes": len(source), "example_lf_sha256": sha(source)}, indent=2) + "\n")
    write("checks/static-summary.json", json.dumps({"commands": records, "all_exit_zero": True,
          "python_ast_files": [path.name for path in python_paths], "collector_fixtures": 9,
          "rust_typecheck_executed": False, "cargo_executed": False, "native_executed": False}, indent=2) + "\n")
    artifacts = []
    for path in sorted(HERE.rglob("*")):
        if path.is_file():
            data = path.read_bytes()
            artifacts.append({"path": path.relative_to(HERE).as_posix(), "bytes": len(data), "sha256": sha(data)})
    manifest = {"schema": 1, "scope": "future real native two-window scoped action/channel functional acceptance",
                "artifact_count": len(artifacts), "artifacts": artifacts,
                "review_manifest_sha256": REVIEW_SHA, "production_modified": False,
                "cargo_executed": False, "native_executed": False, "full_floem_verified": False,
                "performance_acceptance": False, "physical_scanout_verified": False}
    data = (json.dumps(manifest, indent=2) + "\n").encode()
    write("manifest.json", data)
    print(json.dumps({"frozen": True, "artifact_count": len(artifacts), "manifest_sha256": sha(data),
                      "static_exit_codes": [record["exit_code"] for record in records],
                      "cargo_executed": False, "native_executed": False}, indent=2))


if __name__ == "__main__":
    main()
