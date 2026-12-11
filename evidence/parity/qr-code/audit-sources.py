"""Read-only byte and upstream identity audit; Python standard library only."""

from __future__ import annotations

import base64
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import sys
import tarfile
import tomllib


ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def archive_members(data: bytes) -> dict[str, bytes]:
    result: dict[str, bytes] = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for member in archive:
            path = PurePosixPath(member.name)
            assert not path.is_absolute() and ".." not in path.parts, member.name
            assert not member.issym() and not member.islnk(), member.name
            if member.isdir():
                continue
            assert member.isfile(), member.name
            assert member.name not in result, member.name
            stream = archive.extractfile(member)
            assert stream is not None, member.name
            content = stream.read()
            assert len(content) == member.size, member.name
            result[member.name] = content
    return result


def main() -> None:
    if not __debug__:
        raise RuntimeError("Run without -O; source audit assertions must remain enabled")
    # Ensure the assertion mechanism cannot silently be disabled by this workflow.
    try:
        assert False, "assertion self-test"
    except AssertionError:
        pass
    else:
        raise RuntimeError("Assertion self-test failed")

    lock = json.loads((HERE / "source-lock.json").read_bytes())
    assert lock["as_of"] == "2026-12-11"
    assert lock["version"] == "1.8.0"
    assert lock["git_commit"] == "720f62bddb7226106071d4728c292cb1df519ceb"
    files: dict[str, bytes] = {}
    for record in lock["files"]:
        path = (ROOT / record["path"]).resolve()
        assert path.is_relative_to(ROOT.resolve()), record["path"]
        data = path.read_bytes()
        assert len(data) == record["bytes"], record["path"]
        assert hashlib.sha256(data).hexdigest() == record["sha256"], record["path"]
        assert path.name not in files, path.name
        files[path.name] = data

    registry = json.loads(files["crates.json"])
    assert registry["crate"]["max_stable_version"] == lock["version"]
    version = next(item for item in registry["versions"] if item["num"] == lock["version"])
    assert not version["yanked"]
    assert version["checksum"] == lock["crate_sha256"]
    assert version["created_at"] == lock["published_at"]
    assert version["license"] == lock["license"] == "MIT"
    tags = json.loads(files["github-tags.json"])
    tag = next(item for item in tags if item["name"] == lock["git_tag"])
    assert tag["commit"]["sha"] == lock["git_commit"]

    crate = archive_members(files["qrcodegen-1.8.0.crate"])
    prefix = "qrcodegen-1.8.0/"
    manifest = tomllib.loads(crate[prefix + "Cargo.toml"].decode())
    assert manifest["package"]["version"] == lock["version"]
    assert manifest["package"]["license"] == "MIT"
    assert not manifest.get("dependencies")
    assert not manifest.get("build-dependencies")
    assert lock["dependencies"] == []
    vcs = json.loads(crate[prefix + ".cargo_vcs_info.json"])
    assert vcs["git"]["sha1"] == lock["git_commit"]
    assert crate[prefix + "src/lib.rs"] == files["qrcodegen.rs"]
    assert b"MIT License" in files["qrcodegen.rs"]
    assert b"MIT License" in files["qrcodegen.ts"]

    naive = (ROOT / lock["naive_archive"]).read_bytes()
    assert len(naive) == lock["naive_archive_bytes"]
    assert hashlib.sha256(naive).hexdigest() == lock["naive_archive_sha256"]
    assert hashlib.sha1(naive).hexdigest() == lock["naive_archive_sha1"]
    integrity = "sha512-" + base64.b64encode(hashlib.sha512(naive).digest()).decode()
    assert integrity == lock["naive_archive_integrity"]
    members = archive_members(naive)
    assert json.loads(members["package/package.json"])["version"] == lock["naive_ui_version"]
    assert members[lock["naive_member"]] == files["naive-qrcodegen-2.45.3.mjs"]
    print("Verified complete qrcodegen/Naive archives, stable version, Git identity, MIT and zero dependencies; no upstream code executed.")


if __name__ == "__main__":
    try:
        main()
    except (AssertionError, KeyError, OSError, ValueError, RuntimeError, StopIteration) as error:
        print(f"Source audit failed: {error}", file=sys.stderr)
        raise SystemExit(1) from error
