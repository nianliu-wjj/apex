"""Read-only frozen target integrity checks; no collection, builds or native processes."""

import argparse
import hashlib
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = next(path for path in HERE.parents if (path / "Cargo.toml").is_file())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-sha256")
    parser.add_argument("--current-source", choices=["base", "scoped", "queued-cleanup", "all"])
    args = parser.parse_args()
    raw = (HERE / "manifest.json").read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if args.manifest_sha256: assert digest == args.manifest_sha256, "external manifest identity"
    manifest = json.loads(raw)
    entries = manifest["artifacts"]
    paths = {entry["path"] for entry in entries}
    actual = {path.relative_to(HERE).as_posix() for path in HERE.rglob("*") if path.is_file()}
    assert len(paths) == len(entries) == manifest["artifact_count"]
    assert actual == paths | {"manifest.json"}, "exact frozen membership"
    checks = 1
    for entry in entries:
        path = (HERE / entry["path"]).resolve()
        assert path.is_relative_to(HERE)
        data = path.read_bytes()
        assert len(data) == entry["bytes"] and hashlib.sha256(data).hexdigest() == entry["sha256"], entry["path"]
        checks += 1
    if args.current_source:
        groups = ["base"] if args.current_source == "base" else (["scoped", "queued-cleanup"] if args.current_source == "all" else [args.current_source])
        for group in groups:
            source = json.loads((HERE / f"{group}-source.json").read_bytes())
            for entry in source:
                data = (ROOT / entry["path"]).read_bytes().replace(b"\r\n", b"\n")
                assert hashlib.sha256(data).hexdigest() == entry["lf_sha256"], entry["path"]
                checks += 1
    print(json.dumps({"passed": True, "checks": checks, "manifest_sha256": digest,
                      "files_written": 0, "cargo_executed": False, "native_executed": False,
                      "boundary": "static candidate identity only; tests, native channel delivery, pixels and performance remain pending"}, indent=2))


if __name__ == "__main__":
    main()
