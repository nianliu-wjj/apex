"""Read-only MirUI fixed source identity and raw artifact audit; no parity claim."""
import argparse
from datetime import datetime, timezone
from hashlib import sha1, sha256
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import tomllib

PREFIX = "evidence/parity/mirui"
COMMIT = "7fcb3b33cc083fdd9635b9a300d72854d3b7b624"
TREE = "d835b67b9e7f4c04e57d9d65f86e259bdf55f252"
TAG = "v0.61.1"
MANIFEST_SHA256 = "4b20fd6b575d80359c10dcfc91b97b8652062bda2df1bb5cce4e98fe4ba39709"
ARCHIVE_SHA256 = "0e8bcce7cee40684b857ffda998923054d1bec824b324b2949b950bf22157bf6"
EXCLUSIONS = ["bare-metal MCU", "NuttX", "ESP32", "MIRX format"]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def safe_name(name):
    require(isinstance(name, str) and name and "\\" not in name and ":" not in name
            and not name.startswith("/") and all(part not in ("", ".", "..")
                for part in name.split("/")), "unsafe artifact path")
    return PurePosixPath(name).as_posix()


def object_sha(kind, raw):
    return sha1(kind.encode() + b" " + str(len(raw)).encode() + b"\0" + raw).hexdigest()


def tree_bodies(batch):
    cursor, result = 0, {}
    while cursor < len(batch):
        newline = batch.index(b"\n", cursor)
        sha, kind, size = batch[cursor:newline].decode().split()
        end = newline + 1 + int(size)
        body = batch[newline + 1:end]
        require(kind == "tree" and len(body) == int(size) and batch[end:end + 1] == b"\n", "invalid tree batch")
        require(object_sha("tree", body) == sha and sha not in result, "tree hash differs or duplicates")
        result[sha] = body
        cursor = end + 1
    return result


def complete_graph(root, bodies):
    pending, result, visited = [(root, "", ())], {}, set()
    while pending:
        sha, prefix, ancestors = pending.pop()
        require(sha not in ancestors and sha in bodies, "missing or cyclic tree object")
        visited.add(sha)
        raw, cursor = bodies[sha], 0
        while cursor < len(raw):
            space = raw.index(b" ", cursor)
            nul = raw.index(b"\0", space + 1)
            mode, name = raw[cursor:space].decode().zfill(6), raw[space + 1:nul].decode("utf-8")
            require(name and "/" not in name and name not in (".", ".."), "invalid tree child")
            require(nul + 21 <= len(raw), "truncated tree object id")
            child, path = raw[nul + 1:nul + 21].hex(), prefix + name
            require(path not in result and mode in ("040000", "100644", "100755", "120000", "160000"), "tree path/mode differs")
            kind = "tree" if mode == "040000" else "commit" if mode == "160000" else "blob"
            result[path] = {"path": path, "mode": mode, "type": kind, "sha": child}
            if kind == "tree":
                pending.append((child, path + "/", (*ancestors, sha)))
            cursor = nul + 21
    require(visited == set(bodies), "unlinked tree object")
    return result


class Reader:
    def __init__(self, root, source):
        self.root, self.source = root.resolve(), source

    def git(self, *args):
        result = subprocess.run(["git", "-c", "core.fsmonitor=false", "-C", str(self.root), *args],
                                capture_output=True, check=False)
        require(result.returncode == 0, "Git read failed: " + result.stderr.decode("utf-8", "replace"))
        return result.stdout

    def read(self, relative):
        relative = safe_name(relative)
        full = PREFIX + "/" + relative
        if self.source == "index":
            return self.git("show", ":" + full)
        if self.source == "head":
            return self.git("show", "HEAD:" + full)
        path = self.root / full
        require(path.resolve().is_relative_to(self.root) and not path.is_symlink(), "artifact escaped root")
        return path.read_bytes()

    def paths(self):
        if self.source == "worktree":
            base = self.root / PREFIX
            result = set()
            for path in base.rglob("*"):
                require(not path.is_symlink() and path.resolve().is_relative_to(base.resolve()), "artifact symlink/escape")
                if path.is_file():
                    result.add(path.relative_to(base).as_posix())
            return result
        result = set()
        command = ("ls-files", "--stage", "-z", "--", PREFIX) if self.source == "index" else ("ls-tree", "-r", "-z", "HEAD", "--", PREFIX)
        for row in self.git(*command).split(b"\0"):
            if not row:
                continue
            metadata, name = row.split(b"\t", 1)
            fields = metadata.split()
            require(len(fields) == 3 and (fields[2] == b"0" if self.source == "index" else fields[1] == b"blob"), "unmerged/nonblob Git artifact")
            require(fields[0] == b"100644", "artifact stored as executable/symlink")
            name = name.decode("utf-8")
            require(name.startswith(PREFIX + "/"), "Git path escaped evidence")
            relative = safe_name(name[len(PREFIX) + 1:])
            require(relative not in result, "duplicate Git artifact")
            result.add(relative)
        return result


def timestamp(value):
    parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    require(parsed.tzinfo is not None, "release timestamp lacks timezone")
    return parsed.astimezone(timezone.utc)


def selected_release(releases, latest, cutoff, observed):
    candidates = []
    for release in releases:
        if release.get("draft") is not False or release.get("prerelease") is not False:
            continue
        require(release.get("published_at"), "stable release lacks publication identity")
        published = timestamp(release["published_at"])
        if published >= cutoff or published > observed:
            continue
        match = re.fullmatch(r"v?(\d+)\.(\d+)(?:\.(\d+))?", release.get("tag_name", ""))
        require(match is not None, "unknown stable release version")
        candidates.append((tuple(int(part or 0) for part in match.groups()), release))
    require(candidates, "no stable release")
    highest = max(version for version, _ in candidates)
    matches = [release for version, release in candidates if version == highest]
    require(len(matches) == 1, "duplicate highest stable version")
    release = matches[0]
    require(latest["tag_name"] == release["tag_name"] and latest["draft"] is False and latest["prerelease"] is False,
            "latest release disagrees with stable selection")
    return release


def verify(root, source="worktree"):
    reader = Reader(root, source)
    raw_manifest = reader.read("artifact-manifest.json")
    require(sha256(raw_manifest).hexdigest() == MANIFEST_SHA256, "fixed artifact manifest hash differs")
    manifest = json.loads(raw_manifest)
    records = {safe_name(row["path"]): row for row in manifest["files"]}
    require(len(records) == len(manifest["files"]), "duplicate artifact manifest path")
    require(reader.paths() == {*records, "artifact-manifest.json"}, "artifact set differs")
    for path, record in records.items():
        raw = reader.read(path)
        require(len(raw) == record["bytes"] and sha256(raw).hexdigest() == record["sha256"], "raw artifact differs: " + path)
    load = lambda name: json.loads(reader.read(name))
    selection = load("official/discovery/selection.json")
    require(selection["repository"] == "W-Mai/mirui" and selection["tag"] == TAG
            and selection["commit"] == COMMIT and selection["tree"] == TREE, "fixed official identity differs")
    releases = []
    for ordinal in (3, 4):
        releases += load(f"official/discovery/http-{ordinal:03d}.raw")
    require(len(load("official/discovery/http-004.raw")) < 100 and selection["stable_release_page_count"] == 2,
            "release pagination is incomplete")
    release = selected_release(releases, load("official/discovery/http-002.raw"),
                               timestamp(selection["cutoff_exclusive_utc"]), timestamp(selection["observed_at_utc"]))
    require(release == selection["selected_release"] and release["tag_name"] == TAG, "release recomputation differs")
    require(load("official/discovery/http-001.raw")["full_name"].casefold() == "w-mai/mirui", "repository API differs")
    require(load("official/discovery/http-005.raw")["object"]["sha"] == COMMIT, "tag API differs")
    commit_api = load("official/discovery/http-007.raw")
    require(commit_api["sha"] == COMMIT and commit_api["tree"]["sha"] == TREE, "commit API differs")
    git_refs = reader.read("official/discovery/git-006.stdout.raw").decode().splitlines()
    require(COMMIT + "\trefs/tags/" + TAG in git_refs, "Git tag ref differs")
    for path in records:
        if path.startswith("official/discovery/http-") and path.endswith(".json"):
            receipt = load(path)
            body = reader.read(path.removesuffix(".json") + ".raw")
            require(receipt["status"] == 200 and len(body) == receipt["bytes"] and sha256(body).hexdigest() == receipt["sha256"],
                    "HTTP raw receipt differs: " + path)
    commit = reader.read("official/objects/official-commit.raw")
    require(object_sha("commit", commit) == COMMIT and commit.splitlines()[0] == b"tree " + TREE.encode(), "raw commit differs")
    bodies = tree_bodies(reader.read("official/objects/official-trees.batch.raw"))
    graph = complete_graph(TREE, bodies)
    tree = load("official/objects/complete-tree.json")
    require(graph == {row["path"]: row for row in tree["tree"]} and len(bodies) == 550
            and tree["truncated"] is False and not tree["submodules"], "complete linked tree differs")
    blobs = {path: row for path, row in graph.items() if row["type"] == "blob"}
    source_manifest = load("source-manifest.json")
    source_records = {row["path"]: row for row in source_manifest["files"]}
    require(len(blobs) == len(source_records) == len(source_manifest["files"]) == 3323 and set(blobs) == set(source_records), "complete blob manifest differs")
    require(source_manifest["commit"] == COMMIT and source_manifest["root_tree"] == TREE
            and sum(row["bytes"] for row in source_records.values()) == 39_675_511, "source manifest identity differs")
    for path, row in source_records.items():
        require(row["git_sha1"] == blobs[path]["sha"] and row["mode"] == blobs[path]["mode"], "source blob/mode differs: " + path)
    for path in records:
        if path.startswith("selected-source/") or path.startswith("licenses/"):
            name = path.split("/", 1)[1]
            row, raw = source_records[name], reader.read(path)
            require(object_sha("blob", raw) == row["git_sha1"] and sha256(raw).hexdigest() == row["sha256"]
                    and len(raw) == row["bytes"], "selected raw source differs: " + name)
    root_package = tomllib.loads(reader.read("selected-source/Cargo.toml").decode())["package"]
    require(root_package["name"] == "mirui" and root_package["version"] == "0.61.1" and root_package["license"] == "MIT", "root package differs")
    receipt = load("archive-receipt.json")
    require(receipt["commit"] == COMMIT and receipt["bytes"] == 11_158_572 and receipt["sha256"] == ARCHIVE_SHA256,
            "archive receipt differs")
    proof = load("verified-source-identity.json")
    require(proof["commit"] == COMMIT and proof["root_tree"] == TREE and proof["zip_and_inert_source_sha1_sha256_verified"] is True,
            "captured full source proof differs")
    review = load("semantic-review.json")
    require(review["commit"] == COMMIT and review["root_tree"] == TREE and review["exclusions"] == EXCLUSIONS,
            "semantic review identity/exclusions differ")
    require(review["feature_coverage"] == "not_verified" and review["performance_acceptance"] is None
            and not review["family_list_is_complete_semantic_denominator"]
            and not review["lexical_candidates_are_coverage_denominator"] and not review["legacy_40_rows_are_coverage_denominator"], "review falsely claims coverage")
    for contract in review["selected_contracts"]:
        require(contract["coverage_claim"] is False and contract["upstream_test_execution"] == "not_run"
                and contract["apex_implementation_and_execution"] == "pending", "contract falsely claims execution")
        for row in contract["sources"] + contract["upstream_test_sources"]:
            require(row["sha256"] == source_records[row["path"]]["sha256"], "review source hash differs")
            lines = reader.read("selected-source/" + row["path"]).decode().splitlines()
            require(row["anchor"] in lines[row["line"] - 1], "review source anchor differs")
    apex = load("apex-source-identity.json")
    require(apex["before"] == apex["after"] and apex["selected_files_unchanged"] is True
            and apex["apex_behavior_verified"] is False and apex["whole_worktree_identity"] is False,
            "selected Apex snapshot falsely claims behavior or stability")
    for row in apex["before"]:
        name = safe_name(row["path"])
        raw = reader.read("apex-source/" + name)
        require(len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"]
                and sha256(raw.replace(b"\r\n", b"\n")).hexdigest() == row["lf_sha256"],
                "selected Apex captured bytes differ: " + name)
    return {"source": source, "artifact_count": len(records), "all_raw_artifact_bytes_verified": True,
            "repository": "W-Mai/mirui", "tag": TAG, "commit": COMMIT, "root_tree": TREE,
            "linked_tree_count": len(bodies), "blob_count": len(blobs),
            "selected_raw_sources_verified": True, "complete_blob_bytes_reverified_this_run": False,
            "selected_apex_snapshot_file_count": len(apex["before"]),
            "selected_apex_bytes_are_historical_snapshot": True,
            "complete_zip_source_proof": "captured_success_and_locked_raw; use original target for full byte recheck",
            "feature_coverage": "not_verified", "performance_acceptance": None}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--source", choices=("worktree", "index", "head"), default="worktree")
    args = parser.parse_args()
    print(json.dumps(verify(args.root, args.source), indent=2))
