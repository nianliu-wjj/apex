"""Future explicit official metadata/Git/ZIP capture. Import and self-tests never acquire anything."""
import argparse
from datetime import datetime, timezone
from hashlib import sha1, sha256
import json
import os
from pathlib import Path
import re
import subprocess
from urllib.error import HTTPError
from urllib.parse import quote
from urllib.request import Request, urlopen
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REPOSITORY = "W-Mai/mirui"  # Documentation lead; official API identity must be observed before accepting it.
SHA = re.compile(r"[0-9a-f]{40}")
MAX_API = 8 * 1024 * 1024
MAX_ZIP = 256 * 1024 * 1024


def require(condition, message):
    if not condition:
        raise ValueError(message)


def put(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as output:
        json.dump(value, output, indent=2, ensure_ascii=False)
        output.write("\n")


def identity(data):
    return {"bytes": len(data), "sha256": sha256(data).hexdigest()}


def git_sha(kind, raw):
    return sha1(kind.encode() + b" " + str(len(raw)).encode() + b"\0" + raw).hexdigest()


def timestamp(value):
    parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    require(parsed.tzinfo is not None, "timestamp must have an explicit timezone")
    return parsed.astimezone(timezone.utc)


def stable_version(tag):
    match = re.fullmatch(r"v?(\d+)\.(\d+)(?:\.(\d+))?", tag)
    return tuple(int(value or 0) for value in match.groups()) if match else None


def select_release(releases, latest, cutoff, observed):
    candidates, unknown = [], []
    for release in releases:
        if release.get("draft") is not False or release.get("prerelease") is not False:
            continue
        if not release.get("published_at"):
            unknown.append(release)
            continue
        published = timestamp(release["published_at"])
        if published >= cutoff or published > observed:
            continue
        version = stable_version(release.get("tag_name", ""))
        if version is None:
            unknown.append(release)
        else:
            candidates.append((version, release))
    if unknown:
        return {"status": "unresolved_stable_release_version_or_publish_identity", "unknown_releases": unknown}
    if not candidates:
        return {"status": "unresolved_no_official_stable_release_before_cutoff"}
    highest = max(version for version, _ in candidates)
    selected = [release for version, release in candidates if version == highest]
    if len(selected) != 1:
        return {"status": "unresolved_duplicate_highest_version", "candidates": selected}
    selected = selected[0]
    if latest and latest.get("published_at") and timestamp(latest["published_at"]) < cutoff:
        if latest.get("draft") is not False or latest.get("prerelease") is not False or latest.get("tag_name") != selected["tag_name"]:
            return {"status": "unresolved_official_latest_and_highest_stable_conflict", "selected_candidate": selected,
                    "official_latest": latest}
    return {"status": "verified_official_stable_release_metadata", "selected_release": selected,
            "normalized_version_for_ordering_only": list(highest)}


class Capture:
    def __init__(self, directory):
        self.directory, self.number = directory, 0

    def http(self, url, allow_missing=False):
        self.number += 1
        stem = f"http-{self.number:03}"
        request = Request(url, headers={"User-Agent": "Apex-inert-source-inventory", "Accept": "application/vnd.github+json"})
        try:
            with urlopen(request, timeout=25) as response:
                raw, status = response.read(MAX_API + 1), response.status
                headers, final_url = list(response.headers.items()), response.geturl()
        except HTTPError as error:
            raw, status = error.read(MAX_API + 1), error.code
            headers, final_url = list(error.headers.items()), error.geturl()
        except Exception as error:
            put(self.directory / f"{stem}.json", {"url": url, "error": str(error), "response_observed": False})
            raise
        (self.directory / f"{stem}.raw").write_bytes(raw)
        record = {"url": url, "final_url": final_url, "status": status, "headers": headers,
                  **identity(raw), "exceeded_bound": len(raw) > MAX_API}
        put(self.directory / f"{stem}.json", record)
        require(len(raw) <= MAX_API, "API response exceeded bound; no truncated response accepted")
        if status == 404 and allow_missing:
            return None, headers
        require(status == 200, f"official API returned HTTP {status}: {url}")
        return json.loads(raw), headers

    def git(self, arguments, input=None):
        self.number += 1
        stem = f"git-{self.number:03}"
        command = ["git", *arguments]
        environment = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "GIT_NO_LAZY_FETCH": "1"}
        result = subprocess.run(command, cwd=ROOT, env=environment, input=input, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, timeout=120)
        for name, data in (("stdout", result.stdout), ("stderr", result.stderr)):
            (self.directory / f"{stem}.{name}.raw").write_bytes(data)
        put(self.directory / f"{stem}.json", {"command": command, "exit_code": result.returncode,
            "stdout": identity(result.stdout), "stderr": identity(result.stderr)})
        require(result.returncode == 0, f"Git identity command failed: {stem}")
        return result.stdout


def discover(output, cutoff):
    directory = output / "discovery"
    directory.mkdir(parents=True, exist_ok=False)
    capture = Capture(directory)
    observed = datetime.now(timezone.utc)
    repository, _ = capture.http(f"https://api.github.com/repos/{REPOSITORY}")
    canonical = repository["full_name"]
    require(re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", canonical), "unsafe official repository name")
    require(canonical.lower() == REPOSITORY.lower(), "repository lead redirected to another identity; manual review required")
    api = f"https://api.github.com/repos/{canonical}"
    latest, _ = capture.http(api + "/releases/latest", True)
    releases = []
    for page in range(1, 17):
        rows, headers = capture.http(api + f"/releases?per_page=100&page={page}")
        require(isinstance(rows, list), "release page is not a list")
        releases.extend(rows)
        link = next((value for key, value in headers if key.lower() == "link"), "")
        if 'rel="next"' not in link:
            break
    else:
        raise ValueError("release pagination exceeded bound; no partial latest selection")
    require(len({row["id"] for row in releases}) == len(releases), "duplicate release records across pages")
    selection = select_release(releases, latest, cutoff, observed)
    selection.update(repository_metadata=repository, observed_at_utc=observed.isoformat(),
                     cutoff_exclusive_utc=cutoff.isoformat(), stable_release_page_count=page,
                     full_feature_coverage="not_verified")
    if selection["status"] != "verified_official_stable_release_metadata":
        put(directory / "selection.json", selection)
        return
    tag = selection["selected_release"]["tag_name"]
    ref, _ = capture.http(api + "/git/ref/tags/" + quote(tag, safe=""))
    require(ref["ref"] == "refs/tags/" + tag, "official tag ref differs from selected release")
    obj, tag_chain = ref["object"], []
    while obj["type"] == "tag":
        require(SHA.fullmatch(obj["sha"]) and obj["sha"] not in {row["sha"] for row in tag_chain}, "invalid/cyclic annotated tag")
        require(len(tag_chain) < 16, "annotated tag chain too deep")
        value, _ = capture.http(api + "/git/tags/" + obj["sha"])
        tag_chain.append(value)
        obj = value["object"]
    require(obj["type"] == "commit" and SHA.fullmatch(obj["sha"]), "release tag did not peel to a commit")
    clone = f"https://github.com/{canonical}.git"
    refs = capture.git(["ls-remote", "--tags", clone]).decode("utf-8")
    refs = dict(line.split("\t", 1)[::-1] for line in refs.splitlines())
    require(refs.get("refs/tags/" + tag) == ref["object"]["sha"], "Git and official API tag identities differ")
    require(refs.get("refs/tags/" + tag + "^{}", refs.get("refs/tags/" + tag)) == obj["sha"], "Git/API peeled commit differs")
    commit, _ = capture.http(api + "/git/commits/" + obj["sha"])
    require(commit["sha"] == obj["sha"] and SHA.fullmatch(commit["tree"]["sha"]), "official commit/tree identity missing")
    selection.update(repository=canonical, clone_url=clone, tag=tag, tag_object=ref["object"],
                     annotated_tag_chain=tag_chain, commit=obj["sha"], tree=commit["tree"]["sha"])
    put(directory / "selection.json", selection)


def parse_listing(raw):
    require(raw.endswith(b"\0") or not raw, "Git listing is truncated")
    result = []
    for item in raw.split(b"\0")[:-1]:
        header, name = item.split(b"\t", 1)
        mode, kind, sha = header.decode().split()
        require(SHA.fullmatch(sha) and kind in ("tree", "blob", "commit"), "unsupported Git listing object")
        result.append({"path": name.decode("utf-8"), "mode": mode, "type": kind, "sha": sha})
    require(len({row["path"] for row in result}) == len(result), "duplicate Git listing paths")
    return result


def verify_batch(raw, expected):
    cursor, observed = 0, set()
    while cursor < len(raw):
        newline = raw.index(b"\n", cursor)
        sha, kind, size = raw[cursor:newline].decode().split()
        end = newline + 1 + int(size)
        content = raw[newline + 1:end]
        require(kind == "tree" and len(content) == int(size) and raw[end:end + 1] == b"\n", "truncated/non-tree batch")
        require(git_sha(kind, content) == sha and sha not in observed, "tree object hash differs or duplicates")
        observed.add(sha)
        cursor = end + 1
    require(observed == set(expected), "tree object batch is incomplete")


def objects(output):
    selection = json.loads((output / "discovery/selection.json").read_bytes())
    require(selection["status"] == "verified_official_stable_release_metadata" and "commit" in selection,
            "no complete official stable/tag/commit selection")
    directory = output / "objects"
    directory.mkdir(exist_ok=False)
    capture, git_dir = Capture(directory), directory / "official-git"
    capture.git(["init", "--bare", str(git_dir)])
    base = ["-C", str(git_dir), "-c", "core.hooksPath=" + str(directory / "no-hooks"),
            "-c", "maintenance.auto=false", "-c", "fetch.writeCommitGraph=false"]
    tag = selection["tag"]
    capture.git([*base, "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "--no-write-fetch-head",
                 selection["clone_url"], f"refs/tags/{tag}:refs/tags/{tag}"])
    original = capture.git([*base, "show-ref", "--verify", "--hash", "refs/tags/" + tag]).decode().strip()
    require(original == selection["tag_object"]["sha"], "fetched tag object differs from official frozen identity")
    current = original
    for item in selection["annotated_tag_chain"]:
        require(current == item["sha"], "annotated tag chain order differs")
        raw = capture.git([*base, "cat-file", "tag", current])
        require(git_sha("tag", raw) == current and raw.splitlines()[0] == b"object " + item["object"]["sha"].encode(),
                "annotated tag object content differs")
        current = item["object"]["sha"]
    require(current == selection["commit"], "fetched tag did not peel to frozen commit")
    commit = capture.git([*base, "cat-file", "commit", current])
    require(git_sha("commit", commit) == current and commit.splitlines()[0] == b"tree " + selection["tree"].encode(),
            "commit raw hash/tree differs")
    listing = capture.git([*base, "ls-tree", "-r", "-t", "-z", "--full-tree", current])
    rows = parse_listing(listing)
    tree_ids = {selection["tree"], *[row["sha"] for row in rows if row["type"] == "tree"]}
    batch = capture.git([*base, "cat-file", "--batch"], ("\n".join(sorted(tree_ids)) + "\n").encode())
    verify_batch(batch, tree_ids)
    (directory / "official-commit.raw").write_bytes(commit)
    (directory / "official-ls-tree.raw").write_bytes(listing)
    (directory / "official-trees.batch.raw").write_bytes(batch)
    put(directory / "complete-tree.json", {"commit": current, "root_tree": selection["tree"], "truncated": False,
        "scope": "complete official Git recursive tree; all tree SHA1 checked", "tree": rows,
        "blob_count": sum(row["type"] == "blob" for row in rows),
        "submodules": [row for row in rows if row["type"] == "commit"]})


def zip_members(archive, expected):
    members, prefixes, total = {}, set(), 0
    for item in archive.infolist():
        name = item.filename
        require("\\" not in name and not name.startswith("/") and ".." not in name.split("/") and ":" not in name,
                "unsafe ZIP path")
        require(not item.flag_bits & 1, "encrypted source ZIP entry")
        parts = name.split("/")
        require(len(parts) >= 2 and parts[0], "source ZIP has no repository prefix")
        prefixes.add(parts[0])
        if item.is_dir():
            continue
        relative = "/".join(parts[1:])
        require(relative and relative not in members, "duplicate/empty source ZIP file")
        require(item.file_size <= MAX_ZIP, "source ZIP entry exceeds bound")
        total += item.file_size
        require(total <= 1024 * 1024 * 1024, "source ZIP inflated size exceeds bound")
        members[relative] = item
    require(len(prefixes) == 1, "mixed repository ZIP prefixes")
    require(set(members) == set(expected), "ZIP and complete Git blob path sets differ; no subset/export-ignore silently accepted")
    return members


def archive(output):
    selection = json.loads((output / "discovery/selection.json").read_bytes())
    tree = json.loads((output / "objects/complete-tree.json").read_bytes())
    require(tree["commit"] == selection["commit"], "archive/tree commit differs")
    directory = output / "archive"
    directory.mkdir(exist_ok=False)
    url = f"https://codeload.github.com/{selection['repository']}/zip/{selection['commit']}"
    partial, final = directory / "source.zip.partial", directory / "source.zip"
    count, digest = 0, sha256()
    try:
        with urlopen(Request(url, headers={"User-Agent": "Apex-inert-source-inventory"}), timeout=30) as response:
            headers = list(response.headers.items())
            with partial.open("xb") as handle:
                while chunk := response.read(1024 * 1024):
                    handle.write(chunk)
                    digest.update(chunk)
                    count += len(chunk)
                    require(count <= MAX_ZIP, "source ZIP download exceeds bound")
        partial.rename(final)
        put(directory / "download.json", {"url": url, "commit": selection["commit"], "headers": headers,
                                          "bytes": count, "sha256": digest.hexdigest(), "download_complete": True})
    except Exception as error:
        put(directory / "download-error.json", {"url": url, "bytes": count, "partial_sha256": digest.hexdigest(),
            "error": str(error), "download_complete": False})
        raise
    expected = {row["path"]: row for row in tree["tree"] if row["type"] == "blob"}
    source = directory / "repository-source"
    source.mkdir()
    records = []
    with zipfile.ZipFile(final) as zipped:
        members = zip_members(zipped, expected)
        for name, item in sorted(members.items()):
            raw = zipped.read(item)
            require(git_sha("blob", raw) == expected[name]["sha"], f"Git/ZIP blob mismatch: {name}")
            destination = (source / name).resolve()
            require(destination.is_relative_to(source.resolve()), "source escaped inert extraction root")
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(raw)  # Symlink blobs are stored as inert regular bytes, never materialized links.
            records.append({"path": name, "mode": expected[name]["mode"], "git_sha1": expected[name]["sha"], **identity(raw)})
    put(directory / "source-manifest.json", {"commit": selection["commit"], "root_tree": selection["tree"],
        "files": records, "every_git_blob_sha1_verified": True, "submodules": tree["submodules"],
        "full_repository_identity": not tree["submodules"], "source_is_inert": True, "upstream_executed": False,
        "semantic_feature_coverage": "not_verified"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("discover", "objects", "archive"))
    parser.add_argument("--output", type=Path, default=HERE / "acquisition")
    parser.add_argument("--cutoff-utc", default="2026-12-12T00:00:00Z",
                        help="exclusive cutoff; explicit UTC calendar-day default, root may choose timezone boundary")
    args = parser.parse_args()
    output = args.output.resolve()
    require(output.is_relative_to(HERE), "acquisition must stay inside this target candidate")
    if args.phase == "discover":
        discover(output, timestamp(args.cutoff_utc))
    else:
        globals()[args.phase](output)


if __name__ == "__main__":
    main()
