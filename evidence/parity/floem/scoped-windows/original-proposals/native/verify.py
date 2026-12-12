"""Read-only native candidate lock/API/source and Python AST; no collection/builds."""

import argparse
import ast
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-sha256", required=True)
    args = parser.parse_args()
    raw = (HERE / "manifest.json").read_bytes()
    assert sha(raw) == args.manifest_sha256
    manifest = json.loads(raw)
    entries = manifest["artifacts"]
    assert len({item["path"] for item in entries}) == len(entries) == manifest["artifact_count"]
    assert {item["path"] for item in entries} | {"manifest.json"} == {
        path.relative_to(HERE).as_posix() for path in HERE.rglob("*") if path.is_file()
    }
    for item in entries:
        path = (HERE / item["path"]).resolve()
        assert path.is_relative_to(HERE)
        data = path.read_bytes()
        assert len(data) == item["bytes"] and sha(data) == item["sha256"], item["path"]
    api = json.loads((HERE / "api-source.json").read_bytes())
    source = (HERE / "candidate" / api["example_path"]).read_bytes()
    assert len(source) == api["example_bytes"] and sha(source) == api["example_lf_sha256"]
    assert source == (HERE / "scoped_multi_view.rs").read_bytes().replace(b"\r\n", b"\n")
    review = HERE.parent / "floem-scoped-review-proposed"
    assert sha((review / "manifest.json").read_bytes()) == manifest["review_manifest_sha256"]
    assert (review / "manifest.json").read_bytes() == (HERE / "observed/review-manifest.json").read_bytes()
    patch = (HERE / "changes.patch").read_text(encoding="utf-8").splitlines(keepends=True)
    assert patch[0] == "--- /dev/null\n" and patch[1] == "+++ b/" + api["example_path"] + "\n"
    assert patch[2].startswith("@@ -0,0 +1,")
    assert all(line.startswith("+") for line in patch[3:])
    assert "".join(line[1:] for line in patch[3:]).encode() == source
    for path in HERE.glob("*.py"):
        ast.parse(path.read_text(encoding="utf-8"))
    summary = json.loads((HERE / "checks/static-summary.json").read_bytes())
    assert all(record["exit_code"] == 0 for record in summary["commands"])
    print(json.dumps({"passed": True, "artifacts": len(entries), "manifest_sha256": sha(raw),
                      "patch_reconstruction_equal": True, "collector_fixtures": summary["collector_fixtures"],
                      "rust_typecheck_executed": False, "cargo_executed": False, "native_executed": False,
                      "files_written": 0, "full_floem_verified": False, "performance_acceptance": False}, indent=2))


if __name__ == "__main__":
    main()
