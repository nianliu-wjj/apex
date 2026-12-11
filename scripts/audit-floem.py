"""Verify Floem's pinned complete repository; default mode is read-only and offline."""
import argparse
from collections import Counter
import csv
from hashlib import sha1, sha256
import importlib.util
from io import BytesIO, StringIO
import json
from pathlib import Path
import re
import stat
import tomllib
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "evidence/parity/floem"
CACHE = ROOT / "target/reference/floem-inventory-proposed"
assert __debug__, "run without -O; validation assertions must remain enabled"
COMMIT = "574638db95a4cf898f6156fa1db375de7a1d49c3"
ARCHIVE_SIZE = 2_667_454
ARCHIVE_SHA256 = "a384130a7fe82e0dcbaf24087dadecdeedc38fede94b79de1e30ccc64185d91c"
TREE_SHA = "6a4941e8893d5ebdfdb3f5595cd4b8c48ded0452"
TREE_SHA256 = "ace2646f8ba59c0dc9dffceae6e5369816471489f400d040a4d2870e272583e7"
COMMIT_BYTES = 1_667
COMMIT_SHA256 = "f7e04b3dcfd6f0f7912b75a22d5ca54908748ae5eda44329d37172514386430b"
SCANNER_SHA256 = "e749fcb0516b00465324940a380843c8539cb5355125ea64636e7aff28d0319d"
PREFIX = f"floem-{COMMIT}"
ARCHIVE = CACHE / f"{PREFIX}.zip"
SOURCE = CACHE / "repository-source" / PREFIX
SCANNER = ROOT / "scripts/audit-gpui.py"
assert sha256(SCANNER.read_bytes().replace(b"\r\n", b"\n")).hexdigest() == SCANNER_SHA256
spec = importlib.util.spec_from_file_location("gpui_candidate_scanner", SCANNER)
assert spec and spec.loader
scanner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scanner)
MACRO_CALL = re.compile(r"\b([A-Za-z_][A-Za-z_0-9]*)!\s*[\[({]")
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="write fixed evidence inventory outputs")
parser.add_argument("--extract", action="store_true", help="materialize missing inert source files")
args = parser.parse_args()

def output_bytes(name, content):
    destination = (OUT / name).resolve()
    assert destination.is_relative_to(OUT)
    if args.write:
        destination.write_bytes(content)
    else:
        assert destination.read_bytes() == content, f"saved inventory differs: {name}"

def safe_path(name):
    assert name.startswith(PREFIX + "/")
    relative = name[len(PREFIX) + 1:].removesuffix("/")
    if not relative:
        return None
    assert all(part not in ("", ".", "..") and part == part.rstrip(". ")
               and not re.search(r'[\x00-\x1f<>:"\\|?*]', part)
               and not scanner.RESERVED.fullmatch(part) for part in relative.split("/"))
    assert (SOURCE / relative).resolve().is_relative_to(SOURCE)
    return relative

scanner.self_check()
assert [match[1] for match in MACRO_CALL.finditer(scanner.mask_rust(
    'vec![1]; println!("quoted!{}"); /* hidden![] */'))] == ["vec", "println"]
assert safe_path(PREFIX + "/src/lib.rs") == "src/lib.rs"
for bad in ("../escape", "/absolute", "CON.txt", "a\\b"):
    try:
        safe_path(PREFIX + "/" + bad)
    except AssertionError:
        continue
    raise AssertionError("unsafe path accepted")
assert all(path.resolve().is_relative_to(CACHE) for path in (ARCHIVE, SOURCE))
tree_bytes = (OUT / "official-full-tree.json").read_bytes()
assert sha256(tree_bytes).hexdigest() == TREE_SHA256
tree = json.loads(tree_bytes)
identity = json.loads((OUT / "repository-tree-identity.json").read_text())
assert identity["commit"] == COMMIT and tree["sha"] == identity["git_tree"] == TREE_SHA
commit_bytes = (OUT / "official-commit.json").read_bytes()
assert len(commit_bytes) == identity["commit_source"]["bytes"] == COMMIT_BYTES
assert sha256(commit_bytes).hexdigest() == identity["commit_source"]["sha256"] == COMMIT_SHA256
commit = json.loads(commit_bytes)
assert commit["sha"] == COMMIT and commit["tree"]["sha"] == TREE_SHA
assert not tree.get("truncated") and not identity["submodules"]
expected = {item["path"]: item for item in tree["tree"] if item["type"] == "blob"}
assert len(expected) == 243 and sum(item["size"] for item in expected.values()) == 4_739_326
url = f"https://codeload.github.com/lapce/floem/zip/{COMMIT}"
with ARCHIVE.open("rb") as handle:
    raw = handle.read(ARCHIVE_SIZE + 1)
assert len(raw) == ARCHIVE_SIZE and sha256(raw).hexdigest() == ARCHIVE_SHA256
receipt = {"url": url, "commit": COMMIT, "archive_bytes": len(raw),
           "archive_sha256": sha256(raw).hexdigest(), "file": str(ARCHIVE.relative_to(ROOT)),
           "repository_tree_sha": tree["sha"], "tree_bytes": (OUT / "official-full-tree.json").stat().st_size,
           "tree_sha256": sha256((OUT / "official-full-tree.json").read_bytes()).hexdigest(),
           "status": "download_complete_verification_pending"}
if args.write:
    (OUT / "archive-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8", newline="\n")
files, seen, links = {}, set(), []
with ZipFile(BytesIO(raw)) as archive:
    for entry in archive.infolist():
        path = safe_path(entry.filename)
        if path is None:
            assert entry.is_dir()
            continue
        assert path.casefold() not in seen
        seen.add(path.casefold())
        if entry.is_dir():
            continue
        assert path in expected and entry.file_size == expected[path]["size"]
        assert entry.file_size <= 16 * 1024 * 1024
        mode = entry.external_attr >> 16
        assert stat.S_IFMT(mode) in (0, stat.S_IFREG, stat.S_IFLNK)
        assert stat.S_ISLNK(mode) == (expected[path]["mode"] == "120000")
        content = archive.read(entry)
        blob_hash = sha1(b"blob " + str(len(content)).encode() + b"\0" + content).hexdigest()
        assert blob_hash == expected[path]["sha"], f"official Git blob differs: {path}"
        files[path] = content
        if stat.S_ISLNK(mode):
            links.append(path)
assert set(files) == set(expected)
assert sum(len(content) for content in files.values()) == 4_739_326
assert sum(path.endswith(".rs") for path in files) == 183
if SOURCE.exists():
    assert SOURCE.is_dir() and not SOURCE.is_symlink()
    actual_paths = set()
    for path in SOURCE.rglob("*"):
        assert not path.is_symlink() and path.resolve().is_relative_to(SOURCE)
        if path.is_file():
            relative = path.relative_to(SOURCE).as_posix()
            actual_paths.add(relative)
            assert relative in files and path.read_bytes() == files[relative], relative
    assert actual_paths == set(files), "inert source copy differs from the complete archive"
root_manifest = tomllib.loads(files["Cargo.toml"].decode())
assert root_manifest["workspace"]["package"]["version"] == "0.2.0"
assert root_manifest["package"]["name"] == "floem"
manifest = "".join(f"{sha256(content).hexdigest()}  {path}\n"
                   for path, content in sorted(files.items())).encode()
blobs_tsv = "path\tgit_blob_sha1\tmode\tbytes\tsha256\n" + "".join(
    f"{path}\t{expected[path]['sha']}\t{expected[path]['mode']}\t{len(content)}\t{sha256(content).hexdigest()}\n"
    for path, content in sorted(files.items()))
output = StringIO(newline="")
writer = csv.writer(output, delimiter="\t", lineterminator="\n")
writer.writerow(scanner.HEADER)
counts, packages = Counter(), []
for path, content in sorted(files.items()):
    if args.extract:
        destination = (SOURCE / path).resolve()
        assert destination.is_relative_to(SOURCE)
        destination.parent.mkdir(parents=True, exist_ok=True)
        if destination.exists():
            assert destination.is_file() and destination.read_bytes() == content
        else:
            destination.write_bytes(content)  # Symlink target text is an inert ordinary file.
    digest = sha256(content).hexdigest()
    if path.endswith(".rs"):
        text = content.decode("utf-8")
        lines = text.splitlines()
        rows = scanner.rust_candidates(text)
        for match in MACRO_CALL.finditer(scanner.mask_rust(text)):
            line = text.count("\n", 0, match.start()) + 1
            rows.append((line, "macro-call-source", match[1], "review", lines[line - 1].strip()))
        for line, kind, name, visibility, snippet in sorted(set(rows)):
            writer.writerow((path, digest, line, kind, name, visibility, snippet))
            counts[kind] += 1
    elif path.endswith("Cargo.toml"):
        cargo = tomllib.loads(content.decode())
        if "package" in cargo:
            packages.append({"manifest": path, "name": cargo["package"]["name"],
                             "features": cargo.get("features", {}),
                             "target_tables": sorted(cargo.get("target", {}))})
        for feature, dependencies in sorted(cargo.get("features", {}).items()):
            line = next((number for number, text in enumerate(content.decode().splitlines(), 1)
                         if re.match(rf"\s*{re.escape(feature)}\s*=", text)), 1)
            writer.writerow((path, digest, line, "cargo-feature", feature, "review", repr(dependencies)))
            counts["cargo-feature"] += 1
candidates = output.getvalue().encode()
record = {**receipt, "scope": "complete_fixed_commit_repository",
          "status": "all_files_verified_against_official_git_tree_not_parity",
          "file_count": len(files), "rust_file_count": 183, "source_bytes": 4_739_326,
          "symlink_paths_materialized_as_inert_text": links,
          "manifest_sha256": sha256(manifest).hexdigest(),
          "git_blobs_tsv_sha256": sha256(blobs_tsv.encode()).hexdigest(),
          "candidate_sha256": sha256(candidates).hexdigest(),
          "candidate_counts": dict(sorted(counts.items())),
          "workspace_members": root_manifest["workspace"]["members"], "cargo_packages": packages,
          "scanner": {"path": str(SCANNER.relative_to(ROOT)), "sha256": sha256(SCANNER.read_bytes().replace(b"\r\n", b"\n")).hexdigest()},
          "candidate_reachability": "not_compiler_resolved", "function_denominator": "not_established",
          "upstream_executed": False, "cargo_executed": False, "full_parity": "not_verified"}
output_bytes("source-manifest.sha256", manifest)
output_bytes("repository-git-blobs.tsv", blobs_tsv.encode())
output_bytes("public-api-candidates.tsv", candidates)
output_bytes("inventory.json", (json.dumps(record, indent=2) + "\n").encode())
receipt["status"] = record["status"]
output_bytes("archive-receipt.json", (json.dumps(receipt, indent=2) + "\n").encode())
print(json.dumps({key: record[key] for key in ("status", "archive_bytes", "archive_sha256", "file_count",
    "rust_file_count", "source_bytes", "manifest_sha256", "candidate_sha256", "candidate_counts")}, indent=2))
