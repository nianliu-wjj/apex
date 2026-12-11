"""Independent whole-tree linkage/ZIP/source proof. Executes no upstream code or network."""
import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent


def require(condition, message):
    if not condition:
        raise ValueError(message)


def object_sha(kind, raw):
    return sha1(kind.encode() + b" " + str(len(raw)).encode() + b"\0" + raw).hexdigest()


def tree_bodies(batch):
    cursor, result = 0, {}
    while cursor < len(batch):
        newline = batch.index(b"\n", cursor)
        sha, kind, size = batch[cursor:newline].decode().split()
        end = newline + 1 + int(size)
        body = batch[newline + 1:end]
        require(kind == "tree" and len(body) == int(size) and batch[end:end + 1] == b"\n", "invalid batch body")
        require(object_sha("tree", body) == sha and sha not in result, "tree hash differs or duplicates")
        result[sha] = body
        cursor = end + 1
    return result


def complete_graph(root, bodies):
    pending, result, visited = [(root, "", ())], {}, set()
    while pending:
        sha, prefix, ancestors = pending.pop()
        require(sha not in ancestors and sha in bodies, "missing or cyclic tree body")
        visited.add(sha)
        raw, cursor = bodies[sha], 0
        while cursor < len(raw):
            space = raw.index(b" ", cursor)
            nul = raw.index(b"\0", space + 1)
            mode, name = raw[cursor:space].decode().zfill(6), raw[space + 1:nul].decode("utf-8")
            require(name and "/" not in name and name not in (".", ".."), "invalid Git tree child")
            require(nul + 21 <= len(raw), "truncated Git tree object ID")
            child = raw[nul + 1:nul + 21].hex()
            path = prefix + name
            require(path not in result, "duplicate Git tree path")
            kind = "tree" if mode == "040000" else "commit" if mode == "160000" else "blob"
            require(mode in ("040000", "100644", "100755", "120000", "160000"), "unknown Git mode")
            result[path] = {"path": path, "mode": mode, "type": kind, "sha": child}
            if kind == "tree":
                pending.append((child, path + "/", (*ancestors, sha)))
            cursor = nul + 21
    require(visited == set(bodies), "unlinked/orphan tree objects in batch")
    return result


def verify(acquisition):
    selection = json.loads((acquisition / "discovery/selection.json").read_bytes())
    tree = json.loads((acquisition / "objects/complete-tree.json").read_bytes())
    source_manifest = json.loads((acquisition / "archive/source-manifest.json").read_bytes())
    commit = (acquisition / "objects/official-commit.raw").read_bytes()
    require(object_sha("commit", commit) == selection["commit"], "commit raw SHA1 differs")
    require(commit.splitlines()[0] == b"tree " + selection["tree"].encode(), "commit root tree differs")
    bodies = tree_bodies((acquisition / "objects/official-trees.batch.raw").read_bytes())
    graph = complete_graph(selection["tree"], bodies)
    require(graph == {row["path"]: row for row in tree["tree"]}, "complete tree graph and Git listing differ")
    expected = {name: row for name, row in graph.items() if row["type"] == "blob"}
    require(len(expected) == tree["blob_count"] and not tree["submodules"], "blob count/submodule identity differs")
    require(selection["commit"] == tree["commit"] == source_manifest["commit"], "metadata source commit differs")
    records = {row["path"]: row for row in source_manifest["files"]}
    require(set(records) == set(expected) and len(records) == len(source_manifest["files"]), "source record set differs")
    receipt = json.loads((acquisition / "archive/download.json").read_bytes())
    archive = acquisition / "archive/source.zip"
    require(archive.stat().st_size == receipt["bytes"] and sha256(archive.read_bytes()).hexdigest() == receipt["sha256"],
            "ZIP bytes/hash differ")
    with zipfile.ZipFile(archive) as zipped:
        members = {item.filename.split("/", 1)[1]: item for item in zipped.infolist() if not item.is_dir()}
        require(set(members) == set(expected) and len(members) == sum(not item.is_dir() for item in zipped.infolist()),
                "ZIP file set/duplicate differs")
        for name, item in members.items():
            raw = zipped.read(item)
            require(object_sha("blob", raw) == expected[name]["sha"] == records[name]["git_sha1"], "ZIP blob SHA1 differs: " + name)
            require(sha256(raw).hexdigest() == records[name]["sha256"] and len(raw) == records[name]["bytes"], "ZIP blob SHA256 differs: " + name)
            require((acquisition / "archive/repository-source" / name).read_bytes() == raw, "inert source bytes differ: " + name)
            require(records[name]["mode"] == expected[name]["mode"], "Git file mode differs: " + name)
    root_package = tomllib.loads((acquisition / "archive/repository-source/Cargo.toml").read_text(encoding="utf-8"))["package"]
    require(root_package["name"] == "mirui" and root_package["version"] == selection["tag"].removeprefix("v"),
            "root package version/name differs from release")
    release = selection["selected_release"]
    require(release["draft"] is False and release["prerelease"] is False, "selected release is not stable")
    return {"repository": selection["repository"], "tag": selection["tag"], "commit": selection["commit"],
            "root_tree": selection["tree"], "all_linked_tree_object_count": len(bodies), "git_blob_count": len(expected),
            "zip_and_inert_source_sha1_sha256_verified": True, "archive": receipt,
            "root_package_license": root_package.get("license"), "source_identity": "complete_official_fixed_repository",
            "feature_coverage": "not_verified", "performance_acceptance": None}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--acquisition", type=Path, default=HERE / "acquisition")
    args = parser.parse_args()
    require(args.acquisition.resolve().is_relative_to(HERE), "verification escaped target")
    print(json.dumps(verify(args.acquisition), indent=2))
