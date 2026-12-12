"""Acquire fixed public Jalium.UI raw objects/source only; never execute upstream."""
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
OUT = Path(__file__).resolve().parent
assert OUT == ROOT / "target/reference/jalium-inventory-proposed"
FREEZE = ROOT / "evidence/parity/framework-versions-2026-12-11.json"
record = next(row for row in json.loads(FREEZE.read_bytes())["frameworks"] if row["id"] == "jalium-ui")
REPOSITORY = "VeryJokerJal/Jalium.UI"
COMMIT = "73d582762a99e6eec320739b0c79d530aeab16ff"
TAG_OBJECT = "2308c98389f629c19542af6b0fb5545fa08e917c"
assert record["repository"] == "https://github.com/" + REPOSITORY
assert record["version"] == "26.11.2" and record["tag"] == "v26.11.2" and record["source_commit"] == COMMIT
assert record["selected_release"]["id"] == 473766990 and record["selected_release"]["draft"] is False
assert record["selected_release"]["prerelease"] is False
phase = sys.argv[1:]
assert phase in (["freeze"], ["tree"], ["archive"])


def put(relative, raw):
    path = (OUT / relative).resolve()
    assert path.is_relative_to(OUT) and not path.is_symlink() and not path.exists(), relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(raw.encode() if isinstance(raw, str) else raw)


def json_bytes(value):
    return (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode()


if phase == ["freeze"]:
    frozen = {"manifest_path": FREEZE.relative_to(ROOT).as_posix(), "manifest_sha256": sha256(FREEZE.read_bytes()).hexdigest(),
        "selected_framework": record, "selected_release_raw_sources": [], "annotated_tag_object": TAG_OBJECT,
        "acceptance_as_of_date": "2026-12-11", "current_date_does_not_move_acceptance_baseline": True}
    names = {"github_latest_release": "frozen-latest-release.raw.json", "github_releases": "frozen-releases-all.raw.json", "git_tags": "frozen-git-tags.raw.txt"}
    for source in record["sources"]:
        raw = (ROOT / source["observed_file"]).read_bytes()
        assert len(raw) == source["bytes"] and sha256(raw).hexdigest() == source["sha256"]
        relative = names[source["kind"]]
        put(relative, raw)
        frozen["selected_release_raw_sources"].append({**source, "copied_as": relative})
    latest = json.loads((OUT / names["github_latest_release"]).read_bytes())
    assert latest["tag_name"] == record["tag"] and latest["id"] == record["selected_release"]["id"]
    assert latest["draft"] is False and latest["prerelease"] is False
    refs = (OUT / names["git_tags"]).read_text(encoding="utf-8").splitlines()
    assert TAG_OBJECT + "\trefs/tags/" + record["tag"] in refs
    assert COMMIT + "\trefs/tags/" + record["tag"] + "^{}" in refs
    put("frozen-version-identity.json", json_bytes(frozen))
    print(json.dumps({"repository": REPOSITORY, "version": record["version"], "commit": COMMIT,
        "annotated_tag": TAG_OBJECT, "raw_source_count": len(frozen["selected_release_raw_sources"]), "status": "fixed_official_raw_release_tag_identity_not_parity"}, indent=2))
    sys.exit(0)


def http(name, url, limit=4 * 1024 * 1024):
    try:
        with urlopen(Request(url, headers={"User-Agent": "Apex-static-source-audit", "Accept": "application/vnd.github+json"}), timeout=20) as response:
            raw = response.read(limit + 1)
            status, headers = response.status, list(response.headers.items())
    except HTTPError as error:
        raw, status, headers = error.read(limit + 1), error.code, list(error.headers.items())
    except Exception as error:
        put("official-api/" + name + ".error.json", json_bytes({"url": url, "error": str(error), "error_type": type(error).__name__, "raw_http_body_observed": False}))
        raise
    put("official-api/" + name + ".raw", raw)
    put("official-api/" + name + ".json", json_bytes({"url": url, "status": status, "headers": headers,
        "bytes": len(raw), "sha256": sha256(raw).hexdigest(), "bounded_read_limit": limit,
        "observed_at_utc": datetime.now(timezone.utc).isoformat(), "source_identity_authority": "fixed raw Git objects and complete ZIP"}))
    assert len(raw) <= limit, "bounded official API response exceeded; raw retained"
    return json.loads(raw) if status == 200 else None


if phase == ["archive"]:
    url = f"https://codeload.github.com/{REPOSITORY}/zip/{COMMIT}"
    partial, destination = OUT / f"jalium-{COMMIT}.zip.partial", OUT / f"jalium-{COMMIT}.zip"
    assert not partial.exists() and not destination.exists(), "never overwrite an acquisition"
    total, digest = 0, sha256()
    try:
        with urlopen(Request(url, headers={"User-Agent": "Apex-static-source-audit"}), timeout=25) as response:
            status, headers = response.status, list(response.headers.items())
            with partial.open("xb") as handle:
                while chunk := response.read(1024 * 1024):
                    total += len(chunk)
                    assert total <= 256 * 1024 * 1024, "bounded source archive exceeded"
                    handle.write(chunk)
                    digest.update(chunk)
        partial.rename(destination)
        receipt = {"url": url, "commit": COMMIT, "status": status, "headers": headers,
            "archive_file": destination.name, "archive_bytes": total, "archive_sha256": digest.hexdigest(),
            "downloaded_at_utc": datetime.now(timezone.utc).isoformat(), "blob_identity": "pending_whole_tree_verification", "upstream_executed": False}
    except Exception as error:
        raw = error.read(1024 * 1024 + 1) if isinstance(error, HTTPError) else b""
        put("archive-error.raw", raw)
        receipt = {"url": url, "commit": COMMIT, "status": "archive_failed_no_subset_or_HEAD_substitution",
            "partial_bytes": total, "partial_sha256": digest.hexdigest(), "error_type": type(error).__name__,
            "error": str(error), "http_status": error.code if isinstance(error, HTTPError) else None,
            "error_body_bytes": len(raw), "downloaded_at_utc": datetime.now(timezone.utc).isoformat()}
        put("archive-receipt.json", json_bytes(receipt))
        print(json.dumps(receipt, indent=2))
        raise
    put("archive-receipt.json", json_bytes(receipt))
    print(json.dumps({key: receipt[key] for key in ("status", "archive_bytes", "archive_sha256")}, indent=2))
    sys.exit(0)

repository_api = http("repository", f"https://api.github.com/repos/{REPOSITORY}")
if repository_api is not None:
    assert repository_api["full_name"] == REPOSITORY
commit_api = http("commit", f"https://api.github.com/repos/{REPOSITORY}/git/commits/{COMMIT}")
tag_api = http("tag", f"https://api.github.com/repos/{REPOSITORY}/git/tags/{TAG_OBJECT}")
git_dir = OUT / "official-git"
assert not git_dir.exists(), "never overwrite official bare object cache"
environment = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "GIT_NO_LAZY_FETCH": "1"}
commands = []


def git(arguments, input=None):
    command = ["git", *arguments]
    result = subprocess.run(command, cwd=ROOT, env=environment, input=input,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
    ordinal = len(commands) + 1
    stdout_path, stderr_path = f"official-git-logs/{ordinal:03d}.stdout.raw", f"official-git-logs/{ordinal:03d}.stderr.raw"
    put(stdout_path, result.stdout)
    put(stderr_path, result.stderr)
    entry = {"command": command, "exit_code": result.returncode,
        "stdout_path": stdout_path, "stdout_bytes": len(result.stdout), "stdout_sha256": sha256(result.stdout).hexdigest(),
        "stderr_path": stderr_path, "stderr_bytes": len(result.stderr), "stderr_sha256": sha256(result.stderr).hexdigest()}
    put(f"official-git-logs/{ordinal:03d}.json", json_bytes(entry))
    commands.append(entry)
    if result.returncode:
        put("official-git-acquisition-failed.json", json_bytes({"commands": commands, "status": "failed_no_partial_source_substitution"}))
        raise RuntimeError(f"official Git acquisition failed, exit {result.returncode}")
    return result.stdout


git(["init", "--bare", str(git_dir)])
common = ["-C", str(git_dir), "-c", "core.hooksPath=NUL", "-c", "fetch.writeCommitGraph=false", "-c", "maintenance.auto=false"]
for object_id in (COMMIT, TAG_OBJECT):
    git([*common, "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "--no-write-fetch-head", record["repository"] + ".git", object_id])
tag_raw = git(["-C", str(git_dir), "cat-file", "tag", TAG_OBJECT])
assert sha1(b"tag " + str(len(tag_raw)).encode() + b"\0" + tag_raw).hexdigest() == TAG_OBJECT
assert tag_raw.splitlines()[:3] == [("object " + COMMIT).encode(), b"type commit", ("tag " + record["tag"]).encode()]
put("official-tag.raw", tag_raw)
commit_raw = git(["-C", str(git_dir), "cat-file", "commit", COMMIT])
assert sha1(b"commit " + str(len(commit_raw)).encode() + b"\0" + commit_raw).hexdigest() == COMMIT
tree = commit_raw.splitlines()[0].decode().split()[1]
if commit_api is not None:
    assert commit_api["sha"] == COMMIT and commit_api["tree"]["sha"] == tree
if tag_api is not None:
    assert tag_api["sha"] == TAG_OBJECT and tag_api["object"]["sha"] == COMMIT and tag_api["object"]["type"] == "commit"
tree_api = http("recursive-tree", f"https://api.github.com/repos/{REPOSITORY}/git/trees/{tree}?recursive=1", 32 * 1024 * 1024)
root_raw = git(["-C", str(git_dir), "cat-file", "tree", tree])
assert sha1(b"tree " + str(len(root_raw)).encode() + b"\0" + root_raw).hexdigest() == tree
listing = git(["-C", str(git_dir), "ls-tree", "-r", "-z", "--full-tree", COMMIT])
tree_listing = git(["-C", str(git_dir), "ls-tree", "-r", "-t", "-z", "--full-tree", COMMIT])
files, tree_ids = [], {tree}
for row in listing.split(b"\0")[:-1]:
    header, name = row.split(b"\t", 1)
    mode, kind, object_id = header.decode().split()
    files.append({"path": name.decode("utf-8"), "mode": mode, "type": kind, "sha": object_id})
for row in tree_listing.split(b"\0")[:-1]:
    _, kind, object_id = row.split(b"\t", 1)[0].decode().split()
    if kind == "tree":
        tree_ids.add(object_id)
bundle = git(["-C", str(git_dir), "cat-file", "--batch"], ("\n".join(sorted(tree_ids)) + "\n").encode())
cursor, reached = 0, set()
while cursor < len(bundle):
    newline = bundle.index(b"\n", cursor)
    object_id, kind, size = bundle[cursor:newline].decode().split()
    end = newline + 1 + int(size)
    raw = bundle[newline + 1:end]
    assert kind == "tree" and len(raw) == int(size) and bundle[end:end + 1] == b"\n"
    assert sha1(b"tree " + str(len(raw)).encode() + b"\0" + raw).hexdigest() == object_id and object_id not in reached
    reached.add(object_id)
    cursor = end + 1
assert reached == tree_ids
if tree_api is not None and tree_api.get("truncated") is False:
    api_blobs = {row["path"]: {key: row[key] for key in ("path", "mode", "type", "sha")} for row in tree_api["tree"] if row["type"] != "tree"}
    assert api_blobs == {row["path"]: row for row in files}
for name, raw in (("official-commit.raw", commit_raw), ("official-root-tree.raw", root_raw), ("official-ls-tree.raw", listing),
    ("official-git-trees.batch", bundle)):
    put(name, raw)
put("official-full-tree.json", json_bytes({"sha": tree, "truncated": False, "scope": "complete_recursive_fixed_git_objects", "tree": files}))
identity = {"repository": REPOSITORY, "version": record["version"], "tag": record["tag"], "commit": COMMIT, "git_tree": tree,
    "annotated_tag": {"object_sha1": TAG_OBJECT, "bytes": len(tag_raw), "sha256": sha256(tag_raw).hexdigest(), "points_to_commit": COMMIT},
    "commit_raw": {"bytes": len(commit_raw), "sha256": sha256(commit_raw).hexdigest()},
    "root_tree_raw": {"bytes": len(root_raw), "sha256": sha256(root_raw).hexdigest()},
    "recursive_listing_raw": {"bytes": len(listing), "sha256": sha256(listing).hexdigest()},
    "all_tree_objects": {"count": len(reached), "bytes": len(bundle), "sha256": sha256(bundle).hexdigest(), "every_git_sha1_verified": True},
    "blob_count": sum(row["type"] == "blob" for row in files), "submodules": [row for row in files if row["type"] == "commit"],
    "read_commands": commands, "official_recursive_api_available": tree_api is not None,
    "official_recursive_api_truncated": tree_api.get("truncated") if tree_api is not None else None,
    "upstream_executed": False, "dotnet_executed": False, "cargo_executed": False, "full_parity": "not_verified"}
put("repository-tree-identity.json", json_bytes(identity))
print(json.dumps({key: identity[key] for key in ("git_tree", "blob_count", "all_tree_objects", "submodules", "official_recursive_api_available", "official_recursive_api_truncated")}, indent=2))
