"""Verify Jalium.UI's complete pinned repository offline; default mode is read-only.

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
OUT = ROOT / "target/reference/jalium-inventory-proposed"
assert Path(__file__).resolve() == OUT / "audit-jalium.py"
INPUT_SHA256 = "a2b5e7148cbe2073e65be1e338deff3f8e3b49b435e21792b3effe0599b8e491"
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
navigation_spec = importlib.util.spec_from_file_location("frozen_jalium_source_navigation", navigation_path)
assert navigation_spec and navigation_spec.loader
navigation = importlib.util.module_from_spec(navigation_spec)
navigation_spec.loader.exec_module(navigation)
navigation.self_check()

cpp_navigation_path = OUT / "cpp-navigation.py"
assert sha256(cpp_navigation_path.read_bytes()).hexdigest() == inputs["cpp_navigation_sha256"]
cpp_spec = importlib.util.spec_from_file_location("frozen_cpp_navigation", cpp_navigation_path)
assert cpp_spec and cpp_spec.loader
cpp_navigation = importlib.util.module_from_spec(cpp_spec)
cpp_spec.loader.exec_module(cpp_navigation)
cpp_navigation.self_check()
tag_raw = (OUT / "official-tag.raw").read_bytes()
assert git_hash("tag", tag_raw) == inputs["annotated_tag"]["object_sha1"]
assert tag_raw.splitlines()[:3] == [("object " + COMMIT).encode(), b"type commit", b"tag v26.11.2"]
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
        assert path in expected and entry.file_size <= 64 * 1024 * 1024
        total += entry.file_size
        assert total <= 512 * 1024 * 1024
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
projects, cmakes, cargos, npm, markup, source_records, docs, licenses, resources, binaries, json_builds = [], [], [], [], [], [], [], [], [], [], []
cpp_suffixes = {".c", ".cc", ".cpp", ".cxx", ".h", ".hh", ".hpp", ".hxx", ".m", ".mm", ".inl", ".hlsli", ".hlsl", ".metal"}
project_suffixes = {".csproj", ".vcxproj", ".props", ".targets", ".slnx", ".nuspec"}
binary_suffixes = {".dll", ".exe", ".so", ".dylib", ".lib", ".a", ".cso", ".spv", ".ttf", ".otf", ".woff", ".woff2", ".png", ".jpg", ".ico", ".pdf"}
platform_terms = ("windows", "win32", "win64", "darwin", "macos", "osx", "linux", "x11", "wayland", "android", "ios", "tvos", "visionos", "vulkan", "d3d12", "metal", "software")
domains = {"managed_runtime": [], "native_runtime": [], "markup_and_source_generators": [], "packaging": [],
    "platform": [], "examples": [], "tests": [], "vendor": [], "shader_and_resource": [], "tools_and_build": []}

for path, content in sorted(files.items()):
    digest, suffix, basename = sha256(content).hexdigest(), Path(path).suffix.lower(), Path(path).name
    extensions[suffix or "<none>"] += 1
    top_directories[path.split("/", 1)[0] if "/" in path else "<root>"] += 1
    rows, text, language = [], None, None
    if suffix == ".cs":
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = navigation.csharp_candidates(text), "csharp-source"
    elif suffix in cpp_suffixes:
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = cpp_navigation.cpp_candidates(text), "shader-text-source" if suffix in (".hlsl", ".hlsli", ".metal") else "cpp-or-objective-c-source"
    elif suffix == ".rs":
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = scanner.rust_candidates(text), "rust-source"
    elif suffix in (".js", ".mjs", ".ts", ".tsx", ".py"):
        text = content.decode("utf-8-sig", errors="strict")
        rows, language = cpp_navigation.script_candidates(text, suffix), "python-source" if suffix == ".py" else "javascript-or-typescript-source"
    elif suffix in (".jalxaml", ".xaml"):
        text = content.decode("utf-8-sig", errors="strict")
        language = "jalxaml-source" if suffix == ".jalxaml" else "xaml-source"
        nav = navigation.jalxaml_navigation(text)
        markup.append({"path": path, "sha256": digest, **nav})
        rows = [(row["line"], "markup-source", "unresolved", "markup_or_razor_declaration_not_public_API", row["original"]) for row in nav["tags_original"]]
    elif suffix in project_suffixes:
        text = content.decode("utf-8-sig", errors="strict")
        language = "msbuild-or-solution-xml-source"
        projects.append({"path": path, "bytes": len(content), "sha256": digest, **navigation.xml_navigation(content), "original_lines": text.splitlines()})
    elif suffix == ".css":
        text = content.decode("utf-8-sig", errors="strict")
        language = "css-source"
    elif suffix in (".ps1", ".sh", ".bat", ".cmd"):
        text = content.decode("utf-8-sig", errors="strict")
        language = "build-or-platform-script-source-not-executed"
    if language:
        source_languages[language] += 1
    for line, kind, name, visibility, snippet in rows:
        writer.writerow((path, digest, line, kind, name, visibility, snippet))
        candidate_kinds[kind] += 1
    if text is not None:
        masked = navigation.mask_csharp(text) if suffix == ".cs" else cpp_navigation.mask_cpp(text) if suffix in cpp_suffixes else text
        source_records.append({"path": path, "sha256": digest, "language": language, "source_candidates": len(rows),
            "platform_path_candidates": [term for term in platform_terms if term in path.lower()],
            "preprocessor_import_namespace_using_original": [{"line": n, "original": line.strip()}
                for n, line in enumerate(text.splitlines(), 1) if re.match(r"\s*(?:#\s*(?:if|ifdef|ifndef|elif|include|define|pragma)\b|(?:global\s+)?using\s|namespace\s|\[assembly:)", line)],
            "generated_original_markers": [{"line": n, "original": line.strip()}
                for n, line in enumerate(text.splitlines(), 1) if re.search(r"generated|do not edit|DO NOT EDIT", line, re.I)],
            "partial_forwarder_source_candidate": "TypeForwardedTo" in masked or "partial class" in masked,
            "public_reachability_assembly_project_condition_resolution": "not_evaluated; candidates include private/internal/test/vendor/generated/alternate runtime source"})
    if basename == "Cargo.toml":
        cargos.append({"path": path, "sha256": digest, "manifest": tomllib.loads(content.decode("utf-8")), "cargo_executed": False})
    if basename == "package.json":
        npm.append({"path": path, "sha256": digest, "manifest": json.loads(content), "npm_executed": False})
    if basename == "CMakeLists.txt" or suffix == ".cmake":
        text = content.decode("utf-8-sig", errors="strict")
        cmakes.append({"path": path, "sha256": digest, "commands_navigation": cpp_navigation.cmake_commands(text), "original_lines": text.splitlines(), "cmake_executed": False})
    if basename in ("global.json", "NuGet.Config", "nuget.config"):
        json_builds.append({"path": path, "sha256": digest, "original": content.decode("utf-8-sig"), "toolchain_package_restore_executed": False})
    if suffix == ".md":
        text = content.decode("utf-8-sig", errors="strict")
        docs.append({"path": path, "sha256": digest,
            "headings": [{"line": n, "original": line.strip()} for n, line in enumerate(text.splitlines(), 1) if re.match(r"#{1,6}\s", line)],
            "table_lines_original": [{"line": n, "original": line.strip()} for n, line in enumerate(text.splitlines(), 1) if line.lstrip().startswith("|")],
            "documentation_not_automatic_implementation_acceptance": True})
    if re.search(r"license|licence|copying|third.party.notice", basename, re.I):
        licenses.append({"path": path, "bytes": len(content), "sha256": digest, "legal_conclusion": "not_inferred"})
    if suffix in binary_suffixes or ".so.bak-" in path:
        binaries.append({"path": path, "bytes": len(content), "sha256": digest, "binary_never_loaded_or_executed": True})
    if suffix in (".svg", ".png", ".jpg", ".jpeg", ".ttf", ".otf", ".woff2", ".ico", ".hlsl", ".hlsli", ".cso", ".spv", ".metal", ".css", ".jalxaml"):
        resources.append({"path": path, "bytes": len(content), "sha256": digest})
    keys, lower = [], path.lower()
    if path.startswith("src/managed/"): keys.append("managed_runtime")
    if path.startswith("src/native/"): keys.append("native_runtime")
    if suffix in (".jalxaml", ".xaml") or "sourcegenerator" in lower or "/jalium.ui.build/" in lower or "/jalium.ui.xaml/" in lower: keys.append("markup_and_source_generators")
    if path.startswith("src/packaging/") or suffix == ".nuspec": keys.append("packaging")
    if any(term in lower for term in platform_terms): keys.append("platform")
    if path.startswith("samples/"): keys.append("examples")
    if path.startswith("tests/"): keys.append("tests")
    if "third_party/" in lower or "vendor/" in lower: keys.append("vendor")
    if suffix in (".hlsl", ".hlsli", ".cso", ".spv", ".metal", ".svg", ".png", ".ttf", ".woff2", ".ico"): keys.append("shader_and_resource")
    if path.startswith(("tools/", ".tools/", "eng/", ".github/")) or suffix in project_suffixes or basename == "CMakeLists.txt": keys.append("tools_and_build")
    for key in keys:
        domains[key].append({"path": path, "bytes": len(content), "sha256": digest})

metadata = {"scope": "complete fixed official Jalium.UI Git repository; every ZIP blob matched linked complete tree",
    "repository": inputs["repository"], "version": inputs["version"], "tag": inputs["tag"], "commit": COMMIT, "tree": TREE,
    "repository_file_count": len(files), "repository_uncompressed_bytes": total,
    "git_tree_object_count": inputs["all_tree_objects"]["count"], "archive_bytes": ARCHIVE_BYTES, "archive_sha256": ARCHIVE_SHA256,
    "extension_counts": dict(sorted(extensions.items())), "top_level_counts": dict(sorted(top_directories.items())),
    "source_classification_counts": dict(sorted(source_languages.items())), "candidate_kind_counts": dict(sorted(candidate_kinds.items())),
    "public_api_candidate_count": sum(candidate_kinds.values()), "candidate_count_is_not_functional_denominator": True,
    "csproj_count": sum(Path(row["path"]).suffix.lower() == ".csproj" for row in projects),
    "msbuild_solution_manifest_count": len(projects), "msbuild_xml_original_navigation": projects,
    "cmake_file_count": len(cmakes), "cmake_navigation": cmakes, "cargo_manifest_count": len(cargos), "cargo_manifests": cargos,
    "npm_manifest_count": len(npm), "npm_manifests": npm, "toolchain_package_navigation": json_builds,
    "markup_source_count": len(markup), "markup_navigation": markup, "source_navigation": source_records,
    "markdown_count": len(docs), "markdown_navigation": docs, "license_file_count": len(licenses), "license_sources": licenses,
    "inert_binary_count": len(binaries), "inert_binary_identity": binaries, "resource_file_count": len(resources), "resource_identity": resources,
    "domains_complete_path_inventory": domains, "domain_counts": {key: len(rows) for key, rows in domains.items()},
    "domains_overlap_not_semantic_denominator": True, "source_subset_exclusions": [], "old_rea_version": "26.11.1",
    "upstream_dotnet_roslyn_msbuild_nuget_qt_native_compiler_scripts_or_binaries_executed": False,
    "functional_denominator": "not_established", "full_parity": "not_verified", "performance": "not_measured"}
output("repository-manifest.sha256", manifest)
output("repository-git-blobs.tsv", blobs.encode())
output("public-api-candidates.tsv", table.getvalue().encode())
output("repository-metadata.json", json_bytes(metadata))
print(json.dumps({"repository": inputs["repository"], "version": inputs["version"], "commit": COMMIT, "tree": TREE,
    "repository_file_count": len(files), "repository_uncompressed_bytes": total, "git_tree_objects_verified": inputs["all_tree_objects"]["count"],
    "archive_sha256": ARCHIVE_SHA256, "manifest_sha256": sha256(manifest).hexdigest(),
    "public_api_candidates_sha256": sha256(table.getvalue().encode()).hexdigest(), "public_api_candidates": sum(candidate_kinds.values()),
    "source_classification_counts": dict(sorted(source_languages.items())), "csproj_count": metadata["csproj_count"],
    "msbuild_solution_manifest_count": len(projects), "cmake_file_count": len(cmakes), "cargo_manifest_count": len(cargos),
    "npm_manifest_count": len(npm), "markup_source_count": len(markup), "markdown_count": len(docs), "license_file_count": len(licenses),
    "source_identity": "whole_repository_git_blob_verified", "functional_denominator": "not_established",
    "full_parity": "not_verified", "performance": "not_measured", "upstream_executed": False}, indent=2))
