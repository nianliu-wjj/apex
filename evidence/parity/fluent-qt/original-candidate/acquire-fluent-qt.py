"""Acquire only the frozen public fluent-qt commit/tree and inert source ZIP; no checkout/upstream execution."""
from datetime import datetime, timezone
from hashlib import sha1, sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from urllib.error import HTTPError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/fluent-qt-inventory-proposed"
assert Path(__file__).resolve() == OUT / "acquire-fluent-qt.py"
OUT.mkdir(parents=True, exist_ok=True)
FREEZE = ROOT / "evidence/parity/framework-versions-2026-12-11.json"
manifest = json.loads(FREEZE.read_bytes())
record = next(row for row in manifest["frameworks"] if row["id"] == "fluent-qt")
assert record["repository"] == "https://github.com/calvinhxx/Fluent-Qt"
assert record["version"] == "1.13.2" and record["tag"] == "v1.13.2" and record["source_commit"] == "33ab5725a2dfbf78f75971d55b6495f8491afd5c"
assert record["selected_release"]["id"] == 473741295 and record["selected_release"]["tag_name"] == record["tag"]
assert record["selected_release"]["draft"] is False and record["selected_release"]["prerelease"] is False
REPOSITORY = record["repository"].removeprefix("https://github.com/")
assert REPOSITORY == "calvinhxx/Fluent-Qt"
COMMIT = record["source_commit"]
freeze = {"manifest_path": FREEZE.relative_to(ROOT).as_posix(), "manifest_sha256": sha256(FREEZE.read_bytes()).hexdigest(),
    "selected_framework": record, "selected_release_raw_sources": []}
def put_immutable(name, data):
    destination = OUT / name
    assert not destination.is_symlink()
    if destination.exists():
        assert destination.read_bytes() == data, "do not refresh frozen metadata"
    else:
        destination.write_bytes(data)


names = {"github_latest_release": "frozen-latest-release.raw.json", "github_releases": "frozen-releases-all.raw.json", "git_tags": "frozen-git-tags.raw.txt"}
for source in record["sources"]:
    data = (ROOT / source["observed_file"]).read_bytes()
    assert len(data) == source["bytes"] and sha256(data).hexdigest() == source["sha256"]
    destination = names[source["kind"]]
    put_immutable(destination, data)
    freeze["selected_release_raw_sources"].append({**source, "copied_as": destination})
latest = json.loads((OUT / "frozen-latest-release.raw.json").read_bytes())
assert latest["id"] == record["selected_release"]["id"] and latest["tag_name"] == record["tag"]
assert latest["draft"] is False and latest["prerelease"] is False
refs = (OUT / "frozen-git-tags.raw.txt").read_text(encoding="utf-8").splitlines()
TAG_OBJECT = "908e001616696405e215fcc1bc336433c1cfa1f5"
assert TAG_OBJECT + "\trefs/tags/" + record["tag"] in refs
assert COMMIT + "\trefs/tags/" + record["tag"] + "^{}" in refs
freeze["annotated_tag_object"] = TAG_OBJECT
put_immutable("frozen-version-identity.json", (json.dumps(freeze, indent=2) + "\n").encode())
if sys.argv[1:] == ["freeze"]:
    print(json.dumps({"repository": record["repository"], "version": record["version"], "tag": record["tag"],
        "commit": COMMIT, "raw_source_count": len(freeze["selected_release_raw_sources"]),
        "annotated_tag": "908e001616696405e215fcc1bc336433c1cfa1f5",
        "status": "frozen_official_stable_identity_raw_inputs_verified_not_parity"}, indent=2))
    sys.exit(0)
if sys.argv[1:] == ["archive"]:
    url = f"https://codeload.github.com/{REPOSITORY}/zip/{COMMIT}"
    partial = OUT / f"fluent-qt-{COMMIT}.zip.partial"
    destination = OUT / f"fluent-qt-{COMMIT}.zip"
    assert not partial.exists() and not destination.exists(), "do not overwrite an acquisition"
    total, digest = 0, sha256()
    try:
        with urlopen(Request(url, headers={"User-Agent": "Apex-static-source-audit"}), timeout=20) as response:
            headers = list(response.headers.items())
            with partial.open("xb") as handle:
                while chunk := response.read(1024 * 1024):
                    total += len(chunk)
                    assert total <= 128 * 1024 * 1024, "source ZIP exceeded bounded download"
                    handle.write(chunk)
                    digest.update(chunk)
        partial.rename(destination)
        receipt = {"url": url, "commit": COMMIT, "downloaded_at_utc": datetime.now(timezone.utc).isoformat(),
            "file": destination.name, "archive_bytes": total, "archive_sha256": digest.hexdigest(), "headers": headers,
            "status": "complete_archive_download_blob_verification_pending", "upstream_executed": False, "cmake_executed": False, "qt_executed": False}
    except Exception as error:
        raw = error.read(1024 * 1024 + 1) if isinstance(error, HTTPError) else b""
        (OUT / "archive-error.raw").write_bytes(raw)
        receipt = {"url": url, "commit": COMMIT, "downloaded_at_utc": datetime.now(timezone.utc).isoformat(),
            "status": "archive_download_failed_no_subset_or_head_substitution", "partial_bytes": total,
            "partial_sha256": digest.hexdigest(), "error": str(error), "error_type": type(error).__name__,
            "http_status": error.code if isinstance(error, HTTPError) else None, "raw_error_bytes": len(raw)}
        (OUT / "archive-receipt.json").write_bytes((json.dumps(receipt, indent=2) + "\n").encode())
        print(json.dumps(receipt, indent=2))
        raise
    (OUT / "archive-receipt.json").write_bytes((json.dumps(receipt, indent=2) + "\n").encode())
    print(json.dumps({key: receipt[key] for key in ("status", "archive_bytes", "archive_sha256")}, indent=2))
    sys.exit(0)
assert sys.argv[1:] == ["tree"]
url = f"https://api.github.com/repos/{REPOSITORY}/git/commits/{COMMIT}"
try:
    with urlopen(Request(url, headers={"User-Agent": "Apex-static-source-audit", "Accept": "application/vnd.github+json"}), timeout=15) as response:
        raw = response.read(1024 * 1024 + 1)
        assert len(raw) <= 1024 * 1024
        status, headers = response.status, list(response.headers.items())
except HTTPError as error:
    raw = error.read(1024 * 1024 + 1)
    status, headers = error.code, list(error.headers.items())
(OUT / "rest-commit-response.raw").write_bytes(raw)
(OUT / "rest-commit-attempt.json").write_bytes((json.dumps({"url": url, "status": status, "headers": headers,
    "bytes": len(raw), "sha256": sha256(raw).hexdigest(), "source_identity": "official Git objects below are authoritative"}, indent=2) + "\n").encode())
git_dir = OUT / "official-git"
environment = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "GIT_NO_LAZY_FETCH": "1"}
commands = []


def git(args, input=None):
    command = ["git", *args]
    result = subprocess.run(command, cwd=ROOT, env=environment, input=input,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=90)
    commands.append({"command": command, "exit_code": result.returncode,
        "stdout_sha256": sha256(result.stdout).hexdigest(), "stderr_sha256": sha256(result.stderr).hexdigest()})
    if result.returncode:
        (OUT / "git-error-stdout.raw").write_bytes(result.stdout)
        (OUT / "git-error-stderr.raw").write_bytes(result.stderr)
        (OUT / "git-error-commands.json").write_bytes((json.dumps(commands, indent=2) + "\n").encode())
        raise RuntimeError(f"official Git acquisition failed, exit {result.returncode}")
    return result.stdout


assert not git_dir.exists(), "do not overwrite official Git acquisition"
git(["init", "--bare", str(git_dir)])
git(["-C", str(git_dir), "-c", "core.hooksPath=NUL", "-c", "fetch.writeCommitGraph=false", "-c", "maintenance.auto=false",
    "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "--no-write-fetch-head", record["repository"] + ".git", COMMIT])
# Fetch the immutable annotated tag object separately, never a moving ref.
git(["-C", str(git_dir), "-c", "core.hooksPath=NUL", "-c", "fetch.writeCommitGraph=false", "-c", "maintenance.auto=false",
    "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "--no-write-fetch-head", record["repository"] + ".git", TAG_OBJECT])
tag_raw = git(["-C", str(git_dir), "cat-file", "tag", TAG_OBJECT])
assert sha1(b"tag " + str(len(tag_raw)).encode() + b"\0" + tag_raw).hexdigest() == TAG_OBJECT
assert tag_raw.splitlines()[:3] == [("object " + COMMIT).encode(), b"type commit", ("tag " + record["tag"]).encode()]
put_immutable("official-tag.raw", tag_raw)
commit_raw = git(["-C", str(git_dir), "cat-file", "commit", COMMIT])
assert sha1(b"commit " + str(len(commit_raw)).encode() + b"\0" + commit_raw).hexdigest() == COMMIT
tree = commit_raw.splitlines()[0].decode().split()[1]
root_raw = git(["-C", str(git_dir), "cat-file", "tree", tree])
assert sha1(b"tree " + str(len(root_raw)).encode() + b"\0" + root_raw).hexdigest() == tree
listing = git(["-C", str(git_dir), "ls-tree", "-r", "-z", "--full-tree", COMMIT])
tree_listing = git(["-C", str(git_dir), "ls-tree", "-r", "-t", "-z", "--full-tree", COMMIT])
files, tree_ids = [], {tree}
for line in listing.split(b"\0")[:-1]:
    header, path = line.split(b"\t", 1)
    mode, kind, object_id = header.decode().split()
    files.append({"path": path.decode(), "mode": mode, "type": kind, "sha": object_id})
for line in tree_listing.split(b"\0")[:-1]:
    header = line.split(b"\t", 1)[0]
    _, kind, object_id = header.decode().split()
    if kind == "tree":
        tree_ids.add(object_id)
bundle = git(["-C", str(git_dir), "cat-file", "--batch"], ("\n".join(sorted(tree_ids)) + "\n").encode())
cursor, found = 0, set()
while cursor < len(bundle):
    newline = bundle.index(b"\n", cursor)
    object_id, kind, size = bundle[cursor:newline].decode().split()
    end = newline + 1 + int(size)
    content = bundle[newline + 1:end]
    assert kind == "tree" and len(content) == int(size) and bundle[end:end + 1] == b"\n"
    assert sha1(b"tree " + str(len(content)).encode() + b"\0" + content).hexdigest() == object_id
    assert object_id not in found
    found.add(object_id)
    cursor = end + 1
assert found == tree_ids
for name, data in (("official-commit.raw", commit_raw), ("official-root-tree.raw", root_raw),
    ("official-ls-tree.raw", listing), ("official-git-trees.batch", bundle)):
    (OUT / name).write_bytes(data)
(OUT / "official-full-tree.json").write_bytes((json.dumps({"sha": tree, "scope": "complete_recursive_official_fixed_commit_tree", "truncated": False, "tree": files}, indent=2) + "\n").encode())
identity = {"repository": REPOSITORY, "version": record["version"], "tag": record["tag"], "commit": COMMIT, "git_tree": tree,
    "annotated_tag": {"object_sha1": TAG_OBJECT, "bytes": len(tag_raw), "sha256": sha256(tag_raw).hexdigest(), "points_to_commit": COMMIT, "git_object_sha1_verified": True},
    "commit_raw": {"bytes": len(commit_raw), "sha256": sha256(commit_raw).hexdigest(), "git_object_sha1_verified": True},
    "root_tree_raw": {"bytes": len(root_raw), "sha256": sha256(root_raw).hexdigest(), "git_object_sha1_verified": True},
    "recursive_listing_raw": {"bytes": len(listing), "sha256": sha256(listing).hexdigest()},
    "all_tree_objects": {"count": len(found), "bytes": len(bundle), "sha256": sha256(bundle).hexdigest(), "every_git_sha1_verified": True},
    "blob_count": sum(row["type"] == "blob" for row in files), "submodules": [row for row in files if row["type"] == "commit"],
    "read_commands": commands, "upstream_executed": False, "cmake_executed": False, "qt_executed": False, "cargo_executed": False, "go_executed": False, "full_parity": "not_verified"}
(OUT / "repository-tree-identity.json").write_bytes((json.dumps(identity, indent=2) + "\n").encode())
print(json.dumps({key: identity[key] for key in ("git_tree", "blob_count", "all_tree_objects", "submodules")}, indent=2))
