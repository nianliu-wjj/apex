"""Verify Fluent-Qt's complete pinned repository offline; default mode is read-only.

This is source identity and lexical navigation, never functional parity evidence.
Only --write/--extract mutate the exact target/reference candidate directory.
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
ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target/reference/fluent-qt-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-fluent-qt.py"
INPUT_SHA256 = "49000e22ebe6be454af1565600bb2a8dc1407c3afe7195cf24e3cf3c1db01b6d"
INPUTS = OUT / "repository-audit-inputs.json"
assert sha256(INPUTS.read_bytes()).hexdigest() == INPUT_SHA256
inputs = json.loads(INPUTS.read_bytes())
for name, record in inputs["raw_inputs"].items():
    raw_input = (OUT / name).read_bytes()
    assert len(raw_input) == record["bytes"] and sha256(raw_input).hexdigest() == record["sha256"], name
COMMIT, TREE = inputs["commit"], inputs["git_tree"]
ARCHIVE_BYTES, ARCHIVE_SHA256 = inputs["archive_bytes"], inputs["archive_sha256"]
COMMIT_SHA256 = inputs["commit_raw"]["sha256"]
BUNDLE_SHA256 = inputs["all_tree_objects"]["sha256"]
SCANNER_SHA256 = inputs["scanner_sha256_lf"]
PREFIX = inputs["archive_prefix"]
SOURCE = OUT / "repository-source" / PREFIX
SCANNER = ROOT / "scripts/audit-gpui.py"
assert sha256(SCANNER.read_bytes().replace(b"\r\n", b"\n")).hexdigest() == SCANNER_SHA256
spec = importlib.util.spec_from_file_location("pinned_gpui_scanner", SCANNER)
assert spec and spec.loader
scanner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scanner)
MACRO_CALL = re.compile(r"\b([A-Za-z_][A-Za-z_0-9]*)!\s*[\[({]")
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="write deterministic inventory to this target directory")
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
    assert len(commit) == inputs["commit_raw"]["bytes"] and sha256(commit).hexdigest() == COMMIT_SHA256
    assert git_hash("commit", commit) == COMMIT
    assert commit.splitlines()[0] == b"tree " + TREE.encode()
    bundle = (OUT / "official-git-trees.batch").read_bytes()
    assert len(bundle) == inputs["all_tree_objects"]["bytes"] and sha256(bundle).hexdigest() == BUNDLE_SHA256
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
    assert len(trees) == inputs["all_tree_objects"]["count"] and TREE in trees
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
    assert len(listing) == inputs["recursive_listing_raw"]["bytes"]
    assert sha256(listing).hexdigest() == inputs["recursive_listing_raw"]["sha256"]
    listed = {}
    for line in listing.split(b"\0")[:-1]:
        header, name = line.split(b"\t", 1)
        mode, kind, object_id = header.decode("ascii").split()
        path = safe_path(name.decode("utf-8"))
        assert path not in listed
        listed[path] = {"path": path, "mode": mode, "type": kind, "sha": object_id}
    assert listing.endswith(b"\0") and listed == files and len(files) == inputs["blob_count"]
    return files



navigation_path = OUT / "source-navigation.py"
assert sha256(navigation_path.read_bytes()).hexdigest() == inputs["source_navigation_sha256"]
navigation_spec = importlib.util.spec_from_file_location("frozen_fluent_qt_navigation", navigation_path)
assert navigation_spec and navigation_spec.loader
navigation = importlib.util.module_from_spec(navigation_spec)
navigation_spec.loader.exec_module(navigation)
navigation.self_check()
tag_raw = (OUT / "official-tag.raw").read_bytes()
assert git_hash("tag", tag_raw) == inputs["annotated_tag"]["object_sha1"]
assert tag_raw.splitlines()[:3] == [("object " + COMMIT).encode(), b"type commit", b"tag v1.13.2"]
assert sha256((OUT / "frozen-version-identity.json").read_bytes()).hexdigest() == inputs["frozen_version_identity_sha256"]
expected = official_files()
with (OUT / inputs["archive_file"]).open("rb") as handle:
    raw = handle.read(ARCHIVE_BYTES + 1)
assert len(raw) == ARCHIVE_BYTES and sha256(raw).hexdigest() == ARCHIVE_SHA256
files, seen, total = {}, set(), 0
with ZipFile(BytesIO(raw)) as archive:
    for entry in archive.infolist():
        assert entry.filename.startswith(PREFIX + "/"), "official archive root must match exact repository name and commit"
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
assert set(files) == set(expected), "whole fixed repository archive differs from the complete Git tree"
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
            # Git symlink blobs are retained as inert regular files; no link is followed or created.
            destination.write_bytes(content)

manifest = "".join(f"{sha256(content).hexdigest()}  {path}\n" for path, content in sorted(files.items())).encode()
blobs = "path\tgit_blob_sha1\tmode\tbytes\tsha256\n" + "".join(
    f"{path}\t{expected[path]['sha']}\t{expected[path]['mode']}\t{len(content)}\t{sha256(content).hexdigest()}\n"
    for path, content in sorted(files.items()))
table = StringIO(newline="")
writer = csv.writer(table, delimiter="\t", lineterminator="\n")
writer.writerow(scanner.HEADER)
candidate_kinds, source_languages, extensions, top_directories = Counter(), Counter(), Counter(), Counter()
cargos, packages, cmakes, qt_xmls, qmls, python_builds, other_builds, source_records, docs = [], [], [], [], [], [], [], [], []
cpp_suffixes = {".c", ".cc", ".cpp", ".cxx", ".h", ".hh", ".hpp", ".hxx", ".m", ".mm", ".inl"}
shader_suffixes = {".glsl", ".vert", ".frag", ".geom", ".comp", ".tesc", ".tese", ".hlsl", ".metal", ".qsb", ".spv"}
platform_terms = ("windows", "win32", "win64", "darwin", "macos", "osx", "linux", "x11", "wayland", "android", "ios", "wasm", "emscripten", "webassembly")

for path, content in sorted(files.items()):
    digest, actual_suffix, basename = sha256(content).hexdigest(), Path(path).suffix.lower(), Path(path).name
    is_template = actual_suffix == ".in"
    effective_name = basename.removesuffix(".in") if is_template else basename
    suffix = Path(effective_name).suffix.lower()
    extensions[actual_suffix or "<none>"] += 1
    top_directories[path.split("/", 1)[0] if "/" in path else "<root>"] += 1
    rows, text, language, xml = [], None, None, None
    if suffix in (".ts", ".ui", ".qrc", ".xml"):
        xml = navigation.qt_xml(path, content)
        if xml is not None:
            qt_xmls.append({"path": path, "bytes": len(content), "sha256": digest, **xml})
            language = xml["kind"]
    if suffix in cpp_suffixes:
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = navigation.cpp_candidates(text), "cpp-or-objective-c-source"
        if suffix in (".h", ".m", ".mm"):
            for match in re.finditer(r"^[ \t]*([+-])\s*\([^\n)]+\)\s*([A-Za-z_]\w*)", navigation.mask_cpp(text), re.M):
                line = text.count("\n", 0, match.start()) + 1
                rows.append((line, "objc-method-source", match[2], "review_unresolved", text.splitlines()[line - 1].strip()))
    elif suffix == ".qml":
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = navigation.qml_candidates(text), "qml-source"
        qmls.append({"path": path, "sha256": digest, "imports_original": [
            {"line": n, "text": line.strip()} for n, line in enumerate(text.splitlines(), 1) if re.match(r"\s*import\s", line)],
            "source_candidates": len(rows), "qml_engine_executed": False})
    elif suffix == ".rs":
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = scanner.rust_candidates(text), "rust-source"
    elif suffix in (".js", ".mjs", ".ts", ".tsx", ".py") and xml is None:
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = navigation.script_candidates(text, suffix), "python-source" if suffix == ".py" else "javascript-or-typescript-source"
    elif suffix in shader_suffixes:
        language = "shader-binary-source" if suffix in (".qsb", ".spv") else "shader-text-source"
        if language == "shader-text-source":
            text = content.decode("utf-8-sig", errors="strict")
            rows = navigation.cpp_candidates(text)
    if language:
        source_languages[language] += 1
    for line, kind, name, visibility, snippet in rows:
        writer.writerow((path, digest, line, kind, name, visibility, snippet))
        candidate_kinds[kind] += 1
    if text is not None:
        masked = navigation.mask_cpp(text) if suffix in cpp_suffixes else text
        source_records.append({"path": path, "sha256": digest, "language": language, "generation_template": is_template,
            "source_candidates": len(rows), "platform_path_candidates": [term for term in platform_terms if term in path.lower()],
            "preprocessor_or_platform_original": [{"line": n, "text": line.strip()}
                for n, line in enumerate(text.splitlines(), 1) if re.match(r"\s*#\s*(?:if|ifdef|ifndef|elif|include|define)\b", line)
                and (suffix in cpp_suffixes or any(term in line.lower() for term in platform_terms))],
            "generated_original_markers": [{"line": n, "text": line.strip()}
                for n, line in enumerate(text.splitlines(), 1) if re.search(r"generated|do not edit|DO NOT EDIT", line, re.I)],
            "candidate_visibility_and_reachability": "unresolved; includes private/internal/test/platform/generated source"})
    if basename == "Cargo.toml":
        value = tomllib.loads(content.decode("utf-8"))
        cargos.append({"path": path, "sha256": digest, "manifest": value,
            "feature_resolution": "not_executed", "implicit_targets_not_promoted_to_verified_builds": True})
    if basename == "package.json":
        value = json.loads(content)
        packages.append({"path": path, "sha256": digest, "manifest": value, "scripts_executed": False})
    if effective_name == "CMakeLists.txt" or suffix == ".cmake":
        value = content.decode("utf-8-sig", errors="strict")
        cmakes.append({"path": path, "sha256": digest, "generation_template": is_template, "commands_navigation": navigation.cmake_commands(value),
            "original_lines": value.splitlines(), "condition_variables_macro_include_resolution": "not_executed"})
    if effective_name == "pyproject.toml":
        if is_template:
            python_builds.append({"path": path, "sha256": digest, "generation_template": True, "original_lines": content.decode("utf-8").splitlines(), "build_executed": False})
        else:
            python_builds.append({"path": path, "sha256": digest, "manifest": tomllib.loads(content.decode("utf-8")), "build_executed": False})
    elif basename in ("setup.py", "setup.cfg", "requirements.txt") or basename.startswith("requirements-"):
        python_builds.append({"path": path, "sha256": digest, "original_lines": content.decode("utf-8-sig").splitlines(), "executed": False})
    if basename in ("CMakePresets.json", "CMakeUserPresets.json", "vcpkg.json"):
        other_builds.append({"path": path, "sha256": digest, "manifest": json.loads(content), "executed": False})
    elif suffix in (".pro", ".pri") or basename in ("qmldir", "meson.build", "Makefile", ".gitmodules"):
        other_builds.append({"path": path, "sha256": digest, "original_lines": content.decode("utf-8-sig").splitlines(), "executed": False})
    if suffix == ".md":
        value = content.decode("utf-8-sig", errors="strict")
        docs.append({"path": path, "sha256": digest, "generation_template": is_template, "headings": [
            {"line": n, "text": line.strip()} for n, line in enumerate(value.splitlines(), 1) if re.match(r"#{1,6}\s", line)],
            "documentation_is_navigation_not_implementation_acceptance": True})

metadata = {"scope": "complete official fixed repository; every recursive Git blob matched the complete ZIP",
    "repository": inputs["repository"], "version": inputs["version"], "tag": inputs["tag"], "commit": COMMIT, "tree": TREE,
    "archive_bytes": ARCHIVE_BYTES, "archive_sha256": ARCHIVE_SHA256, "repository_file_count": len(files),
    "repository_uncompressed_bytes": total, "git_tree_object_count": inputs["all_tree_objects"]["count"],
    "extension_counts": dict(sorted(extensions.items())), "top_level_counts": dict(sorted(top_directories.items())),
    "source_classification_counts": dict(sorted(source_languages.items())), "candidate_kind_counts": dict(sorted(candidate_kinds.items())),
    "public_api_candidate_count": sum(candidate_kinds.values()), "candidate_count_is_not_functional_denominator": True,
    "cargo_manifest_count": len(cargos), "package_manifest_count": len(packages), "cmake_file_count": len(cmakes),
    "qml_source_count": len(qmls), "qt_xml_count": len(qt_xmls), "qt_xml_kind_counts": dict(sorted(Counter(row["kind"] for row in qt_xmls).items())),
    "python_build_metadata_count": len(python_builds), "other_build_metadata_count": len(other_builds),
    "markdown_count": sum(not row["generation_template"] for row in docs), "markdown_template_count": sum(row["generation_template"] for row in docs),
    "cargo_manifests": cargos, "npm_package_manifests": packages, "cmake_navigation": cmakes, "qml_navigation": qmls,
    "qt_xml_navigation": qt_xmls, "python_build_metadata": python_builds, "other_build_metadata": other_builds,
    "source_navigation": source_records, "markdown_navigation": docs,
    "source_subset_exclusions": [], "old_rea_version": "1.13.0", "old_13_qml_exclusions_inherited": False,
    "upstream_code_macro_compiler_qt_qml_moc_rcc_uic_shiboken_executed": False,
    "functional_denominator": "not_established", "full_parity": "not_verified", "performance": "not_measured"}
output("repository-manifest.sha256", manifest)
output("repository-git-blobs.tsv", blobs.encode())
output("public-api-candidates.tsv", table.getvalue().encode())
output("repository-metadata.json", json_bytes(metadata))
print(json.dumps({"repository": inputs["repository"], "version": inputs["version"], "commit": COMMIT, "tree": TREE,
    "repository_file_count": len(files), "repository_uncompressed_bytes": total,
    "git_tree_objects_verified": inputs["all_tree_objects"]["count"], "archive_sha256": ARCHIVE_SHA256,
    "manifest_sha256": sha256(manifest).hexdigest(), "public_api_candidates_sha256": sha256(table.getvalue().encode()).hexdigest(),
    "public_api_candidates": sum(candidate_kinds.values()), "source_classification_counts": dict(sorted(source_languages.items())),
    "cargo_manifest_count": len(cargos), "package_manifest_count": len(packages), "cmake_file_count": len(cmakes),
    "qml_source_count": len(qmls), "qt_xml_count": len(qt_xmls),
    "markdown_count": sum(not row["generation_template"] for row in docs), "markdown_template_count": sum(row["generation_template"] for row in docs),
    "source_identity": "whole_repository_git_blob_verified", "functional_denominator": "not_established",
    "full_parity": "not_verified", "performance": "not_measured", "upstream_executed": False}, indent=2))
