"""Verify NSH's complete pinned repository offline; default mode is read-only.

This is source identity and lexical navigation, never functional parity evidence.
Only --write creates missing immutable evidence; --extract creates missing inert cache source.
No upstream build, macro expansion, hook, script, example or network is executed.
"""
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
import sys
import tomllib
from zipfile import ZipFile

assert __debug__, "do not disable validation with -O"
sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "evidence/parity/nsh"
CACHE = ROOT / "target/reference/nsh-inventory-proposed"
assert Path(__file__).resolve() == ROOT / "scripts/audit-nsh.py"
COMMIT = "24aaed6cad66d4456cbaae5145694dd9c1aafae0"
TREE = "8f8767c8e264361f276dce0026611173b047797c"
ARCHIVE_BYTES = 29_146_580
ARCHIVE_SHA256 = "5aca0e8e5c04e60955b9321de951fa7bf541b2b5b87b4a24ea156665e2a3b278"
COMMIT_SHA256 = "410ff1e050847de42cca8ee4fc8b80a5c9a9dbfee907b0880d7ce6ab4e8fb093"
BUNDLE_SHA256 = "46acc2c4a9b27738765d76aacc8fa28dc4e03721498c4558670b6537ed7b13ea"
SCANNER_SHA256 = "e749fcb0516b00465324940a380843c8539cb5355125ea64636e7aff28d0319d"
PREFIX = f"nsh-{COMMIT}"
SOURCE = CACHE / "repository-source" / PREFIX
SCANNER = ROOT / "scripts/audit-gpui.py"
assert sha256(SCANNER.read_bytes().replace(b"\r\n", b"\n")).hexdigest() == SCANNER_SHA256
spec = importlib.util.spec_from_file_location("pinned_gpui_scanner", SCANNER)
assert spec and spec.loader
scanner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scanner)
MACRO_CALL = re.compile(r"\b([A-Za-z_][A-Za-z_0-9]*)!\s*[\[({]")
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create missing immutable formal inventory; refuse replacing different bytes")
parser.add_argument("--extract", action="store_true", help="materialize a missing complete inert source copy")
args = parser.parse_args()


def git_hash(kind, content):
    return sha1(kind.encode() + b" " + str(len(content)).encode() + b"\0" + content).hexdigest()


def safe_path(relative):
    assert relative and all(part not in ("", ".", "..") and part == part.rstrip(". ")
        and not re.search(r'[\x00-\x1f<>:"\\|?*]', part)
        and not scanner.RESERVED.fullmatch(part) for part in relative.split("/")), relative
    assert (SOURCE / relative).resolve().is_relative_to(SOURCE), relative
    return relative


def output(name, data):
    destination = (OUT / name).resolve()
    assert destination.is_relative_to(OUT)
    assert not destination.is_symlink()
    if args.write and not destination.exists():
        destination.write_bytes(data)
    else:
        assert destination.read_bytes() == data, f"saved immutable inventory differs: {name}"


def json_bytes(value):
    return (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode()


def decode_tree(raw):
    entries, cursor = [], 0
    while cursor < len(raw):
        space, zero = raw.index(b" ", cursor), raw.index(b"\0", cursor)
        assert cursor < space < zero and zero + 21 <= len(raw)
        mode = raw[cursor:space].decode("ascii")
        name = raw[space + 1:zero].decode("utf-8")
        assert "/" not in name
        safe_path(name)
        entries.append((mode, name, raw[zero + 1:zero + 21].hex()))
        cursor = zero + 21
    assert cursor == len(raw)
    assert len({name for _, name, _ in entries}) == len(entries)
    return entries


def official_files():
    commit = (OUT / "official-commit.raw").read_bytes()
    assert len(commit) == 534 and sha256(commit).hexdigest() == COMMIT_SHA256
    assert git_hash("commit", commit) == COMMIT
    assert commit.splitlines()[0] == b"tree " + TREE.encode()
    bundle = (OUT / "official-git-trees.batch").read_bytes()
    assert len(bundle) == 200_393 and sha256(bundle).hexdigest() == BUNDLE_SHA256
    trees, cursor = {}, 0
    while cursor < len(bundle):
        newline = bundle.index(b"\n", cursor)
        object_id, kind, size = bundle[cursor:newline].decode("ascii").split()
        assert kind == "tree" and re.fullmatch("[0-9a-f]{40}", object_id)
        end = newline + 1 + int(size)
        raw = bundle[newline + 1:end]
        assert len(raw) == int(size) and bundle[end:end + 1] == b"\n"
        assert git_hash("tree", raw) == object_id and object_id not in trees
        trees[object_id] = raw
        cursor = end + 1
    assert len(trees) == 495 and TREE in trees
    assert trees[TREE] == (OUT / "official-root-tree.raw").read_bytes()
    files, reached = {}, set()

    def walk(object_id, prefix, ancestors):
        assert object_id not in ancestors and object_id in trees
        reached.add(object_id)
        for mode, name, child in decode_tree(trees[object_id]):
            path = safe_path(prefix + name)
            if mode == "40000":
                walk(child, path + "/", ancestors | {object_id})
            else:
                assert mode in ("100644", "100755", "120000"), f"unexpected submodule/mode {mode}: {path}"
                assert path not in files
                files[path] = {"path": path, "mode": mode, "type": "blob", "sha": child}
    walk(TREE, "", set())
    assert reached == set(trees), "unused/missing complete recursive tree object"
    retained = json.loads((OUT / "official-full-tree.json").read_bytes())
    assert retained["sha"] == TREE and retained["truncated"] is False
    assert {row["path"]: row for row in retained["tree"]} == files
    listing = (OUT / "official-ls-tree.raw").read_bytes()
    assert len(listing) == 369_454
    assert sha256(listing).hexdigest() == "1d5afbf6f0ceb9fb445503b8f9d471467580cf349106cd6eda1e4bcc13e69fd9"
    listed = {}
    for line in listing.split(b"\0")[:-1]:
        header, name = line.split(b"\t", 1)
        mode, kind, object_id = header.decode("ascii").split()
        path = safe_path(name.decode("utf-8"))
        assert path not in listed
        listed[path] = {"path": path, "mode": mode, "type": kind, "sha": object_id}
    assert listing.endswith(b"\0") and listed == files and len(files) == 3894
    return files


def mask_other(text):
    """Conservative C-style lexical mask; templates are wholly blanked.

    Regex literals, JSX grammar, template interpolation, language visibility and
    generated API are not resolved. Rows are navigation hints, not a parsed API.
    """
    result, cursor = list(text), 0
    while cursor < len(text):
        end = None
        if text.startswith("//", cursor):
            end = text.find("\n", cursor)
            if end < 0:
                end = len(text)
        elif text.startswith("/*", cursor):
            finish = text.find("*/", cursor + 2)
            end = finish + 2 if finish >= 0 else len(text)
        elif text[cursor] in "\"'`":
            quote, finish = text[cursor], cursor + 1
            while finish < len(text):
                if text[finish] == "\\":
                    finish += 2
                elif text[finish] == quote:
                    end = finish + 1
                    break
                else:
                    finish += 1
            if end is None:
                end = len(text)
        if end is None:
            cursor += 1
        else:
            for index in range(cursor, min(end, len(text))):
                if text[index] not in "\r\n":
                    result[index] = " "
            cursor = end
    return "".join(result)


def other_candidates(text, suffix):
    masked, rows = mask_other(text), []
    if suffix in (".ts", ".tsx", ".js", ".mjs"):
        pattern = re.compile(r"^[ \t]*(?:export[ \t]+(?:default[ \t]+)?(?:declare[ \t]+)?(?:async[ \t]+)?)"
            r"(?:(const|let|var|function|class|interface|type|enum|namespace)\s+([\w$]+)|([*{]))", re.M)
        for match in pattern.finditer(masked):
            kind = "js-export-" + (match[1] or "reexport")
            rows.append((match.start(), kind, match[2] or "<reexport>"))
        for match in re.finditer(r"^[ \t]*export[ \t]+default\b", masked, re.M):
            rows.append((match.start(), "js-default-source", "default"))
        for match in re.finditer(r"\b(?:module\.exports|exports\.([\w$]+))\s*=", masked):
            rows.append((match.start(), "js-commonjs-source", match[1] or "module.exports"))
    elif suffix in (".java", ".swift", ".c", ".h"):
        for match in re.finditer(r"\b(public|protected|open)\s+(?:(?:static|final|abstract|override|class|struct|enum|func|var|let)\s+)*([A-Za-z_][\w]*)", masked):
            rows.append((match.start(), "native-visibility-source", match[2]))
        if suffix in (".c", ".h"):
            for match in re.finditer(r"^[ \t]*(?:extern\s+)?[A-Za-z_]\w*(?:[ \t*]+[A-Za-z_]\w*)*[ \t*]+([A-Za-z_]\w*)\s*\(", masked, re.M):
                rows.append((match.start(), "c-declaration-source", match[1]))
    lines = text.splitlines()
    for offset, kind, name in sorted(set(rows)):
        line = text.count("\n", 0, offset) + 1
        # Anchored export whitespace may include preceding newlines.
        snippet = " ".join(text[offset:offset + 500].splitlines()[0].split())
        if not snippet:
            snippet = " ".join(lines[min(line, len(lines) - 1)].split())
        yield line, kind, name, "review", snippet


scanner.self_check()
assert [m[1] for m in MACRO_CALL.finditer(scanner.mask_rust('vec![1]; println!("quoted!{}"); /* hidden![] */'))] == ["vec", "println"]
for bad in ("../escape", "/absolute", "CON.txt", "a\\b", "a//b", "a/b."):
    try:
        safe_path(bad)
    except AssertionError:
        continue
    raise AssertionError("unsafe path accepted")
sample_other = 'export const x = "text"; // export const hidden = 1;'
assert len(mask_other(sample_other)) == len(sample_other)
assert [row[2] for row in other_candidates('export const real = 1;\n// export const fake = 2;\nconst s = `export const hidden = 1;`;', ".ts")] == ["real"]
expected = official_files()
with (CACHE / f"{PREFIX}.zip").open("rb") as handle:
    raw = handle.read(ARCHIVE_BYTES + 1)
assert len(raw) == ARCHIVE_BYTES and sha256(raw).hexdigest() == ARCHIVE_SHA256
files, seen, total = {}, set(), 0
with ZipFile(BytesIO(raw)) as archive:
    for entry in archive.infolist():
        assert entry.filename.startswith(PREFIX + "/")
        path = entry.filename[len(PREFIX) + 1:].removesuffix("/")
        if not path:
            assert entry.is_dir()
            continue
        safe_path(path)
        assert path.casefold() not in seen, f"duplicate/case-colliding archive path: {path}"
        seen.add(path.casefold())
        assert not entry.flag_bits & 1, "encrypted archive entry"
        if entry.is_dir():
            assert entry.file_size == 0
            continue
        assert path in expected and entry.file_size <= 16 * 1024 * 1024
        total += entry.file_size
        assert total <= 256 * 1024 * 1024
        mode = entry.external_attr >> 16
        assert stat.S_IFMT(mode) in (0, stat.S_IFREG, stat.S_IFLNK)
        assert stat.S_ISLNK(mode) == (expected[path]["mode"] == "120000")
        content = archive.read(entry)
        assert len(content) == entry.file_size
        assert git_hash("blob", content) == expected[path]["sha"], f"official blob differs: {path}"
        files[path] = content
assert set(files) == set(expected) and total == 81_504_474
assert sum(path.endswith(".rs") for path in files) == 1626
assert sum(path.endswith((".ts", ".tsx")) for path in files) == 1177
if SOURCE.exists():
    assert SOURCE.is_dir() and not SOURCE.is_symlink()
    actual = set()
    for path in SOURCE.rglob("*"):
        assert not path.is_symlink() and path.resolve().is_relative_to(SOURCE)
        if path.is_file():
            relative = path.relative_to(SOURCE).as_posix()
            assert relative in files and path.read_bytes() == files[relative]
            actual.add(relative)
    assert actual == set(files), "inert source copy differs from complete archive"
if args.extract:
    for path, content in sorted(files.items()):
        destination = (SOURCE / path).resolve()
        assert destination.is_relative_to(SOURCE)
        destination.parent.mkdir(parents=True, exist_ok=True)
        if destination.exists():
            assert destination.is_file() and destination.read_bytes() == content
        else:
            destination.write_bytes(content)
manifest = "".join(f"{sha256(content).hexdigest()}  {path}\n" for path, content in sorted(files.items())).encode()
blobs = "path\tgit_blob_sha1\tmode\tbytes\tsha256\n" + "".join(
    f"{path}\t{expected[path]['sha']}\t{expected[path]['mode']}\t{len(content)}\t{sha256(content).hexdigest()}\n"
    for path, content in sorted(files.items()))
table = StringIO(newline="")
writer = csv.writer(table, delimiter="\t", lineterminator="\n")
writer.writerow(scanner.HEADER)
counts, languages, cargos, packages = Counter(), Counter(), [], []
for path, content in sorted(files.items()):
    digest, suffix = sha256(content).hexdigest(), Path(path).suffix
    rows = []
    if suffix == ".rs":
        text = content.decode("utf-8")
        rows = scanner.rust_candidates(text)
        lines = text.splitlines()
        for match in MACRO_CALL.finditer(scanner.mask_rust(text)):
            line = text.count("\n", 0, match.start()) + 1
            rows.append((line, "macro-call-source", match[1], "review", lines[line - 1].strip()))
        languages[suffix] += 1
    elif suffix in (".ts", ".tsx", ".js", ".mjs", ".java", ".swift", ".c", ".h") or path.endswith(".d.ts.txt"):
        lexical_suffix = ".ts" if path.endswith(".d.ts.txt") else suffix
        rows = list(other_candidates(content.decode("utf-8"), lexical_suffix))
        languages[".d.ts.txt" if path.endswith(".d.ts.txt") else suffix] += 1
    if path.endswith("Cargo.toml"):
        text = content.decode("utf-8")
        cargo = tomllib.loads(text)
        record = {"path": path, "sha256": digest, "package": cargo.get("package", {}),
            "workspace": cargo.get("workspace", {}), "features": cargo.get("features", {}),
            "target_tables": cargo.get("target", {}), "lib": cargo.get("lib", {}),
            "bin": cargo.get("bin", []), "example": cargo.get("example", []),
            "test": cargo.get("test", []), "bench": cargo.get("bench", []),
            "build_script": cargo.get("package", {}).get("build", "auto-detection-not-resolved"),
            "dependencies": cargo.get("dependencies", {}),
            "dev_dependencies": cargo.get("dev-dependencies", {}),
            "build_dependencies": cargo.get("build-dependencies", {})}
        cargos.append(record)
        parent = Path(path).parent.as_posix()
        prefix = "" if parent == "." else parent + "/"
        record["implicit_target_source_candidates"] = sorted(candidate for candidate in files
            if candidate.startswith(prefix) and (
                candidate[len(prefix):] in ("build.rs", "src/lib.rs", "src/main.rs") or
                (candidate[len(prefix):].startswith(("src/bin/", "examples/", "tests/", "benches/"))
                 and candidate.endswith(".rs") and (
                     len(candidate[len(prefix):].split("/")) == (3 if candidate[len(prefix):].startswith("src/bin/") else 2)
                     or Path(candidate).name == "main.rs"))))
        for feature, dependencies in sorted(cargo.get("features", {}).items()):
            line = next((number for number, value in enumerate(text.splitlines(), 1)
                if re.match(rf"\s*{re.escape(feature)}\s*=", value)), 1)
            rows.append((line, "cargo-feature", feature, "review", repr(dependencies)))
    elif path.endswith("package.json"):
        package = json.loads(content)
        packages.append({"path": path, "sha256": digest, "metadata": package})
    for line, kind, name, visibility, snippet in sorted(set(rows)):
        writer.writerow((path, digest, line, kind, name, visibility, snippet))
        counts[kind] += 1
assert len(cargos) == 43 and len(packages) == 2
root_cargo = next(row for row in cargos if row["path"] == "Cargo.toml")
assert root_cargo["workspace"]["package"]["version"] == "0.9.0"
candidates = table.getvalue().encode()
metadata = {"cargo_manifests": cargos, "package_json": packages,
    "implicit_cargo_target_discovery": "not_compiler_resolved",
    "nested_gpui_workspace": "crates/gpui is excluded from root workspace but its complete source and manifests are included",
    "build_and_generator_paths": sorted(path for path in files if Path(path).name == "build.rs"
        or path.startswith(("crates/nsh-macros/", "crates/nsh-bundler/", "crates/xtask/"))),
    "target_paths": sorted(path for path in files if path.startswith(("crates/nsh-platform-", "crates/gpui/", "platform/"))),
    "upstream_executed": False, "cargo_executed": False}
record = {"repository": "longbridge/nsh", "version": "0.9.0", "tag": "v0.9.0", "commit": COMMIT,
    "git_tree": TREE, "scope": "complete_fixed_commit_repository",
    "status": "every_archive_blob_and_all_recursive_git_tree_objects_verified_not_parity",
    "archive_file": f"{PREFIX}.zip", "archive_bytes": ARCHIVE_BYTES, "archive_sha256": ARCHIVE_SHA256,
    "tree_object_count": 495, "file_count": len(files), "source_bytes": total,
    "symlink_paths_materialized_as_inert_text": sorted(path for path in expected if expected[path]["mode"] == "120000"),
    "rust_file_count": 1626, "ts_tsx_file_count": 1177,
    "suffix_counts": dict(sorted(Counter(Path(path).suffix for path in files).items())),
    "lexically_scanned_file_counts": dict(sorted(languages.items())),
    "manifest_sha256": sha256(manifest).hexdigest(), "git_blobs_tsv_sha256": sha256(blobs.encode()).hexdigest(),
    "candidate_sha256": sha256(candidates).hexdigest(), "candidate_counts": dict(sorted(counts.items())),
    "metadata_sha256": sha256(json_bytes(metadata)).hexdigest(),
    "scanner": {"path": "scripts/audit-gpui.py", "canonical_lf_sha256": SCANNER_SHA256},
    "candidate_reachability": "not_compiler_or_language_parser_resolved",
    "function_denominator": "not_established", "full_parity": "not_verified",
    "upstream_executed": False, "cargo_executed": False,
    "lexical_limitations": ["No Rust macro expansion or cfg/reexport reachability", "No JSX/TypeScript grammar or template interpolation resolution",
        "No Java/Swift/C visibility or generated bindings resolution", "Tests/examples/website/vendor sources retained without classifying as public feature API",
        "Other asset/config/docs/generated languages are byte-inventoried, not API-parsed"]}
output("source-manifest.sha256", manifest)
output("repository-git-blobs.tsv", blobs.encode())
output("public-api-candidates.tsv", candidates)
output("features-and-targets.json", json_bytes(metadata))
output("inventory.json", json_bytes(record))
print(json.dumps({key: record[key] for key in ("status", "commit", "git_tree", "archive_bytes", "archive_sha256",
    "tree_object_count", "file_count", "source_bytes", "rust_file_count", "ts_tsx_file_count",
    "manifest_sha256", "candidate_sha256", "candidate_counts", "function_denominator", "full_parity")}, indent=2))
