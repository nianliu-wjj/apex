"""Verify MyGo's complete pinned repository offline; default mode is read-only.

This is source identity and lexical navigation, never functional parity evidence.
Only --write creates missing immutable formal output; --extract restores missing inert cache source.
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
OUT = ROOT / "evidence/parity/mygo"
CACHE = ROOT / "target/reference/mygo-inventory-proposed"
assert Path(__file__).resolve() == ROOT / "scripts/audit-mygo.py"
COMMIT = "a6b1443931c10e6308c5fec726ec9544ee54bba5"
TREE = "2f3d949137c2cbf6a70ebcfb6c898e6c88a80c11"
ARCHIVE_BYTES = 12232450
ARCHIVE_SHA256 = "7f026b09793089e5317f93ea3d9f33b56c874a39726f4c7927bf4831efea6bf6"
COMMIT_SHA256 = "c22b0917f354cfe0ac798518bc35c3adaa69c167f1eaaf6d946525b7618d3db6"
BUNDLE_SHA256 = "2c6a8921b92bfff22e3096dd3da0885ae15de88b687655f82f9e75225feeb4da"
SCANNER_SHA256 = "e749fcb0516b00465324940a380843c8539cb5355125ea64636e7aff28d0319d"
PREFIX = f"mygo-{COMMIT}"
SOURCE = CACHE / "repository-source" / PREFIX
SCANNER = ROOT / "scripts/audit-gpui.py"
assert sha256(SCANNER.read_bytes().replace(b"\r\n", b"\n")).hexdigest() == SCANNER_SHA256
spec = importlib.util.spec_from_file_location("pinned_gpui_scanner", SCANNER)
assert spec and spec.loader
scanner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scanner)
MACRO_CALL = re.compile(r"\b([A-Za-z_][A-Za-z_0-9]*)!\s*[\[({]")
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="create missing immutable formal inventory; never replace differing bytes")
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
    if args.write:
        if destination.exists():
            assert destination.read_bytes() == data, f"do not refresh existing inventory: {name}"
        else:
            destination.write_bytes(data)
    else:
        assert destination.read_bytes() == data, f"saved inventory differs: {name}"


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
    assert len(commit) == 728 and sha256(commit).hexdigest() == COMMIT_SHA256
    assert git_hash("commit", commit) == COMMIT
    assert commit.splitlines()[0] == b"tree " + TREE.encode()
    bundle = (OUT / "official-git-trees.batch").read_bytes()
    assert len(bundle) == 169674 and sha256(bundle).hexdigest() == BUNDLE_SHA256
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
    assert len(trees) == 379 and TREE in trees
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
    assert len(listing) == 270434
    assert sha256(listing).hexdigest() == "9956472f63916f7aa78f9dcb46d30742a6ed44d807afdc33d5d3c1d9f21b3679"
    listed = {}
    for line in listing.split(b"\0")[:-1]:
        header, name = line.split(b"\t", 1)
        mode, kind, object_id = header.decode("ascii").split()
        path = safe_path(name.decode("utf-8"))
        assert path not in listed
        listed[path] = {"path": path, "mode": mode, "type": kind, "sha": object_id}
    assert listing.endswith(b"\0") and listed == files and len(files) == 3308
    return files


def mask_other(text, go=False):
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
                if text[finish] == "\\" and not (go and quote == "`"):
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
assert set(files) == set(expected) and total == 37132880
assert sum(path.endswith(".go") for path in files) == 2452
assert sum(path.endswith((".ts", ".tsx")) for path in files) == 125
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

GO_OS = set("aix android darwin dragonfly freebsd hurd illumos ios js linux nacl netbsd openbsd plan9 solaris wasip1 windows zos".split())
GO_ARCH = set("386 amd64 amd64p32 arm armbe arm64 arm64be loong64 mips mipsle mips64 mips64le mips64p32 mips64p32le ppc ppc64 ppc64le riscv riscv64 s390 s390x sparc sparc64 wasm".split())


def go_candidates(text):
    """Lexical source candidates; does not parse Go or resolve exported reachability.

    Exported identifiers use Unicode Lu detection. Grouped const/var names,
    methods and struct/interface fields are retained; body-local declarations
    are excluded by lexical brace depth. Generics, anonymous embedding and
    generated/cgo promotion are not language/type resolved.
    """
    masked = mask_other(text, go=True)
    depth, parens, exported_type, group, rows = 0, 0, None, None, []
    for line_number, (raw, clean) in enumerate(zip(text.splitlines(), masked.splitlines()), 1):
        stripped = clean.strip()
        if depth == 0:
            match = re.match(r"func\s+(?:\(([^)]+)\)\s*)?([^\W\d]\w*)\s*(?:\[|\()", stripped)
            if match and match[2][0].isupper():
                rows.append((line_number, "go-export-method" if match[1] else "go-export-function", match[2], "lexical-export", raw.strip()))
            match = re.match(r"(type|const|var)\s+([^\W\d]\w*)\b", stripped)
            if match and match[2][0].isupper():
                rows.append((line_number, "go-export-" + match[1], match[2], "lexical-export", raw.strip()))
            if re.match(r"(?:const|var)\s*\(", stripped):
                group = stripped.split()[0]
            elif group and parens > 0:
                match = re.match(r"([^\W\d]\w*(?:\s*,\s*[^\W\d]\w*)*)\b", stripped)
                if match:
                    for name in re.split(r"\s*,\s*", match[1]):
                        if name[0].isupper():
                            rows.append((line_number, "go-export-" + group + "-group", name, "lexical-export", raw.strip()))
            match = re.match(r"type\s+([^\W\d]\w*)\s*(?:\[[^\]]*\]\s*)?(struct|interface)\s*\{", stripped)
            exported_type = (match[1], match[2]) if match and match[1][0].isupper() else None
        elif depth == 1 and exported_type:
            match = re.match(r"([^\W\d]\w*(?:\s*,\s*[^\W\d]\w*)*)\b", stripped)
            if match:
                for name in re.split(r"\s*,\s*", match[1]):
                    if name[0].isupper():
                        rows.append((line_number, "go-export-" + exported_type[1] + "-member", exported_type[0] + "." + name, "lexical-member", raw.strip()))
        depth += clean.count("{") - clean.count("}")
        parens += clean.count("(") - clean.count(")")
        assert depth >= 0 and parens >= 0, "unbalanced masked Go delimiters"
        if parens == 0:
            group = None
        if depth == 0:
            exported_type = None
    assert depth == 0 and parens == 0, "unbalanced Go source"
    return rows


sample_go = 'package x\n// func Hidden() {}\nfunc Public() { var BodyLocal int; _ = `func Fake(){}` }\nfunc (s *State) Method(){}\ntype State struct {\n Value int\n hidden int\n}\nconst (\n Group = 1\n hidden = 2\n)\n'
assert [row[2] for row in go_candidates(sample_go)] == ["Public", "Method", "State", "State.Value", "Group"]
assert [row[2] for row in go_candidates('package x\nfunc Raw() { _ = `\\\\?\\`; _ = "quoted \\\" brace }" }\n')] == ["Raw"]
manifest = "".join(f"{sha256(content).hexdigest()}  {path}\n" for path, content in sorted(files.items())).encode()
blobs = "path\tgit_blob_sha1\tmode\tbytes\tsha256\n" + "".join(
    f"{path}\t{expected[path]['sha']}\t{expected[path]['mode']}\t{len(content)}\t{sha256(content).hexdigest()}\n"
    for path, content in sorted(files.items()))
table = StringIO(newline="")
writer = csv.writer(table, delimiter="\t", lineterminator="\n")
writer.writerow(scanner.HEADER)
counts, languages, cargos, packages, modules, sums, works, go_records = Counter(), Counter(), [], [], [], [], [], []
def media_fixture(path, content):
    """Identify only packet-valid MPEG-TS files under the video fixture tree."""
    return (path.startswith("ui/video/testdata/") and path.endswith(".ts")
        and len(content) >= 188 and len(content) % 188 == 0
        and all(content[offset] == 0x47 for offset in range(0, len(content), 188)))

assert media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(187))
assert not media_fixture("packages/a.ts", bytes([0x47]) + bytes(187))
assert not media_fixture("ui/video/testdata/synthetic.ts", b"export function Go() {}")
assert not media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(188))
assert not media_fixture("ui/video/testdata/synthetic.ts", bytes([0x47]) + bytes(187) + bytes(188))
media_fixtures = []
directories = {}
for path, content in sorted(files.items()):
    digest, suffix, basename = sha256(content).hexdigest(), Path(path).suffix, Path(path).name
    rows = []
    if media_fixture(path, content):
        media_fixtures.append({"path": path, "bytes": len(content), "sha256": digest,
            "format": "MPEG transport stream fixture", "packet_bytes": 188,
            "packet_count": len(content) // 188, "all_packet_sync_bytes_verified": True})
    elif suffix == ".go":
        text = content.decode("utf-8-sig")
        masked = mask_other(text, go=True)
        try:
            rows = go_candidates(text)
        except AssertionError as error:
            raise AssertionError(f"Go scanner source {path}: {error}") from error
        package_matches = list(re.finditer(r"^\s*package\s+([^\W\d]\w*)", masked, re.M))
        assert len(package_matches) == 1, path
        package = package_matches[0][1]
        parts = basename.removesuffix(".go").removesuffix("_test").split("_")
        platforms = [part for part in parts[-2:] if part in GO_OS or part in GO_ARCH]
        directives = [{"line": n, "text": line.strip()} for n, line in enumerate(text.splitlines(), 1)
            if re.match(r"\s*//\s*(?:go:|\+build\s)", line)]
        cgo = bool(re.search(r'\bimport\s*(?:\(\s*)?"C"', text))
        record = {"path": path, "sha256": digest, "package": package,
            "test_source": basename.endswith("_test.go"), "filename_platform_candidates": platforms,
            "build_constraints": [row for row in directives if re.match(r"//\s*(?:go:build|\+build)", row["text"])],
            "directives": directives, "cgo_import_C_lexical_candidate": cgo,
            "cgo_directives": [{"line": n, "text": line.strip()} for n, line in enumerate(text.splitlines(), 1) if re.match(r"\s*(?://\s*)?#cgo\s", line)],
            "generated_comment_candidates": [{"line": n, "text": line.strip()} for n, line in enumerate(text.splitlines(), 1)
                if "Code generated" in line or "DO NOT EDIT" in line],
            "main_function_lexical_candidate": bool(re.search(r"^func\s+main\s*\(", masked, re.M))}
        go_records.append(record)
        directory = Path(path).parent.as_posix()
        group = directories.setdefault(directory, {"path": directory, "package_names": set(), "go_files": [], "test_files": [], "main_candidates": []})
        group["package_names"].add(package)
        group["test_files" if record["test_source"] else "go_files"].append(path)
        if record["main_function_lexical_candidate"]:
            group["main_candidates"].append(path)
        for row in directives:
            rows.append((row["line"], "go-directive-source", row["text"].split()[0].removeprefix("//"), "review", row["text"]))
        languages[suffix] += 1
    elif suffix == ".rs":
        text = content.decode()
        rows = scanner.rust_candidates(text)
        languages[suffix] += 1
    elif suffix in (".ts", ".tsx", ".js", ".mjs", ".java", ".swift", ".c", ".h", ".m", ".metal", ".hlsl", ".glsl", ".vert", ".frag", ".vs", ".fs", ".kage", ".kt", ".kts", ".zig"):
        text = content.decode("utf-8-sig")
        rows = list(other_candidates(text, ".c" if suffix == ".m" else suffix))
        if suffix in (".m", ".h"):
            for match in re.finditer(r"^[ \t]*([+-])\s*\([^\n)]+\)\s*([A-Za-z_]\w*)", mask_other(text), re.M):
                line = text.count("\n", 0, match.start()) + 1
                rows.append((line, "objc-method-source", match[2], "review", text.splitlines()[line - 1].strip()))
        languages[suffix] += 1
    if basename in ("go.mod", "go.work"):
        text = content.decode()
        go_manifest = {"path": path, "sha256": digest, "raw_lines": text.splitlines(),
            "declarations_lexical": [{"line": n, "kind": match[1], "text": match[2]} for n, line in enumerate(text.splitlines(), 1)
                if (match := re.match(r"\s*(module|go|toolchain|require|replace|exclude|retract|tool|use)\s+(.+)", line))]}
        (modules if basename == "go.mod" else works).append(go_manifest)
    elif basename in ("go.sum", "go.work.sum"):
        sums.append({"path": path, "sha256": digest, "bytes": len(content), "entries": content.decode().splitlines()})
    elif basename == "Cargo.toml":
        cargos.append({"path": path, "sha256": digest, "metadata": tomllib.loads(content.decode())})
    elif basename == "package.json":
        packages.append({"path": path, "sha256": digest, "metadata": json.loads(content)})
    for line, kind, name, visibility, snippet in sorted(set(rows)):
        writer.writerow((path, digest, line, kind, name, visibility, snippet))
        counts[kind] += 1
assert {"go_modules": len(modules), "go_sums": len(sums), "go_work": len(works), "cargo_manifests": len(cargos), "package_json": len(packages)} == {'go_modules': 1, 'go_sums': 1, 'go_work': 0, 'cargo_manifests': 5, 'package_json': 16}
assert "module github.com/egoist/mygo" in next(row for row in modules if row["path"] == "go.mod")["raw_lines"]
for row in directories.values():
    row["package_names"] = sorted(row["package_names"])
metadata = {"media_fixtures": media_fixtures, "go_modules": modules, "go_sums": sums, "go_work": works, "go_source_metadata": go_records,
    "go_package_directory_candidates": list(directories.values()), "cargo_manifests": cargos, "package_json": packages,
    "native_and_shader_paths": sorted(path for path in files if path.startswith(("internal/platform/", "internal/darwin/", "internal/linux/", "internal/windows/", "internal/web/", "internal/render/", "internal/scene/", "internal/text/", "internal/vec/", "native/", "audio/", "ffi/"))
        or Path(path).suffix in (".m", ".h", ".c", ".metal", ".metallib", ".hlsl", ".dxbc", ".glsl", ".spv", ".vert", ".frag", ".vs", ".fs", ".kage", ".kt", ".kts", ".swift", ".zig", ".s", ".S")),
    "build_and_generator_paths": sorted(path for path in files if path.startswith(("cmd/", "tools/", "scripts/", "website/", "packages/", ".github/", "native/", "plugins/"))
        or Path(path).suffix in (".sh", ".ps1", ".py", ".yml") or Path(path).name in ("Makefile", "Taskfile.yml")),
    "example_and_test_paths": sorted(path for path in files if path.startswith(("examples/", "internal/componentdemo/")) or path.endswith("_test.go")),
    "committed_binary_candidates_never_executed": sorted(path for path in files if Path(path).suffix in (".test", ".metallib", ".dxbc", ".spv", ".wasm", ".o", ".obj", ".a", ".lib", ".dll", ".dylib", ".so", ".exe")),
    "vendor_and_third_party_paths": sorted(path for path in files if path.startswith(("vendor/", "third_party/", "third-party/")) or "/vendor/" in path or "/third_party/" in path),
    "target_discovery": "source lexical metadata only; Go/build-tag/cgo/link/generator/compiler reachability not resolved",
    "upstream_executed": False, "cargo_executed": False, "go_executed": False}
candidates = table.getvalue().encode()
record = {"repository": "egoist/mygo", "version": "0.11.1", "tag": "v0.11.1", "commit": COMMIT,
    "git_tree": TREE, "scope": "complete_fixed_commit_repository",
    "status": "every_archive_blob_and_all_recursive_git_tree_objects_verified_not_parity",
    "archive_file": f"{PREFIX}.zip", "archive_bytes": ARCHIVE_BYTES, "archive_sha256": ARCHIVE_SHA256,
    "tree_object_count": 379, "file_count": len(files), "source_bytes": total,
    "symlink_paths_materialized_as_inert_text": sorted(path for path in expected if expected[path]["mode"] == "120000"),
    "go_file_count": sum(path.endswith(".go") for path in files), "go_test_source_count": sum(path.endswith("_test.go") for path in files),
    "go_module_count": len(modules), "cargo_manifest_count": len(cargos), "package_json_count": len(packages),
    "ts_tsx_suffix_file_count": sum(path.endswith((".ts", ".tsx")) for path in files),
    "typescript_tsx_source_file_count": sum(languages[suffix] for suffix in (".ts", ".tsx")),
    "mpeg_transport_stream_fixture_count": len(media_fixtures),
    "suffix_counts": dict(sorted(Counter(Path(path).suffix for path in files).items())),
    "lexically_scanned_file_counts": dict(sorted(languages.items())),
    "manifest_sha256": sha256(manifest).hexdigest(), "git_blobs_tsv_sha256": sha256(blobs.encode()).hexdigest(),
    "candidate_sha256": sha256(candidates).hexdigest(), "candidate_counts": dict(sorted(counts.items())),
    "metadata_sha256": sha256(json_bytes(metadata)).hexdigest(),
    "scanner": {"path": "scripts/audit-gpui.py", "canonical_lf_sha256": SCANNER_SHA256},
    "candidate_reachability": "not_compiler_or_language_parser_resolved", "function_denominator": "not_established", "full_parity": "not_verified",
    "upstream_executed": False, "cargo_executed": False, "go_executed": False,
    "lexical_limitations": ["Go export candidates include test/example/internal declarations; package reachability is not resolved",
        "No Go grammar/typechecking, Unicode category exactness, grouped type declarations, anonymous embedding, generic promotion or cgo binding resolution",
        "No Go build-tag evaluation, generator execution or transitive dependency download",
        "Native Objective-C/C/JS and shader rows are source hints, not ABI/backend/runtime behavior",
        "Website/template/asset/config/binary sources are byte-inventoried without executing them",
        "MyGo REA v0.11.1 uses a different local commit and counts; old benchmark claims are not inherited as fixed-tag parity evidence"]}
output("source-manifest.sha256", manifest)
output("repository-git-blobs.tsv", blobs.encode())
output("public-api-candidates.tsv", candidates)
output("features-and-targets.json", json_bytes(metadata))
output("inventory.json", json_bytes(record))
print(json.dumps({key: record[key] for key in ("status", "commit", "git_tree", "archive_bytes", "archive_sha256", "tree_object_count", "file_count", "source_bytes", "go_file_count", "go_test_source_count", "go_module_count", "cargo_manifest_count", "manifest_sha256", "candidate_sha256", "candidate_counts", "function_denominator", "full_parity")}, indent=2))
