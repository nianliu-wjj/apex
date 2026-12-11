"""Read fixed whole-repository docs/build navigation; default is offline/read-only.

Tables, headers and build options are source locators, never a functional
denominator or automatic parity result. --write may only create missing output.
"""
import argparse
from collections import Counter
import csv
from hashlib import sha256
import json
from pathlib import Path
import re

ROOT = next(parent for parent in Path(__file__).resolve().parents
    if (parent / "Cargo.toml").is_file() and (parent / "crates").is_dir())
FORMAL_ROOT = Path(__file__).resolve().parents[1]
OUT = FORMAL_ROOT / "evidence/parity/fluent-qt"
RAW = OUT / "original-candidate"
CACHE = ROOT / "target/reference/fluent-qt-inventory-proposed"
SOURCE = CACHE / "repository-source/Fluent-Qt-33ab5725a2dfbf78f75971d55b6495f8491afd5c"
assert Path(__file__).resolve() == FORMAL_ROOT / "scripts/audit-fluent-qt-docs.py"
assert sha256((OUT / "repository-manifest.sha256").read_bytes()).hexdigest() == "fc297a893e28f323fbb484348e34880df0ac3114b6c4ad704746bea638469db0"
assert sha256((OUT / "repository-metadata.json").read_bytes()).hexdigest() == "060333443a61acab2767bdd5cba607e9feceffc04b7001b6688bce7a7ad590fd"
metadata = json.loads((OUT / "repository-metadata.json").read_bytes())
with (OUT / "repository-git-blobs.tsv").open(encoding="utf-8", newline="") as handle:
    blobs = {row["path"]: row for row in csv.DictReader(handle, delimiter="\t")}
assert len(blobs) == metadata["repository_file_count"]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true")
args = parser.parse_args()


def read(path):
    location = SOURCE / path
    assert location.resolve().is_relative_to(SOURCE) and not location.is_symlink()
    raw = location.read_bytes()
    assert len(raw) == int(blobs[path]["bytes"]) and sha256(raw).hexdigest() == blobs[path]["sha256"], path
    return raw.decode("utf-8-sig", errors="strict")


def write(name, value):
    data = (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode()
    destination = OUT / name
    assert not destination.is_symlink()
    if args.write and not destination.exists():
        destination.write_bytes(data)
    else:
        assert destination.read_bytes() == data, "do not refresh original documentation navigation"
    return sha256(data).hexdigest()


docs, headers, categories = [], [], Counter()
for path, blob in sorted(blobs.items()):
    if path.endswith((".md", ".md.in")):
        text = read(path)
        docs.append({"path": path, "sha256": blob["sha256"], "generation_template": path.endswith(".in"),
            "headings": [{"line": n, "original": line.strip()} for n, line in enumerate(text.splitlines(), 1) if re.match(r"#{1,6}\s", line)],
            "table_line_navigation": [{"line": n, "original": line.strip()} for n, line in enumerate(text.splitlines(), 1) if line.lstrip().startswith("|")],
            "links_original_navigation": [{"line": n, "original_target": match[1]} for n, line in enumerate(text.splitlines(), 1)
                for match in re.finditer(r"\]\(([^)]+)\)", line)],
            "acceptance_inferred": False})
    if path.startswith(("include/", "src/components/")) and path.endswith(".h"):
        text = read(path)
        internal = "/private/" in path or path.endswith("_p.h")
        category = path.split("/")[2] if path.startswith("src/components/") else "umbrella"
        categories[category + ("/internal" if internal else "/candidate")] += 1
        headers.append({"path": path, "sha256": blob["sha256"], "internal_source_hint": internal, "category_hint": category,
            "include_original_navigation": [{"line": n, "original": line.strip()}
                for n, line in enumerate(text.splitlines(), 1) if re.match(r"\s*#\s*include\b", line)],
            "public_or_functional_contract_not_inferred_from_path": True})
assert sum(not row["generation_template"] for row in docs) == metadata["markdown_count"]
assert sum(row["generation_template"] for row in docs) == metadata["markdown_template_count"]
domains = {"qml_and_qt_quick": [], "python_bindings": [], "generators_and_designer": [],
    "platform_and_webassembly": [], "examples": [], "tests": [], "vendor_and_licenses": [], "shader_and_resource": []}
for path, blob in sorted(blobs.items()):
    lower = path.lower()
    keys = []
    if "qml" in lower or path.endswith(".qml"):
        keys.append("qml_and_qt_quick")
    if path.startswith("bindings/pyside6/"):
        keys.append("python_bindings")
    if path.startswith(("tools/onboarding/", "tools/designer/")) or path.endswith(".in"):
        keys.append("generators_and_designer")
    if path.startswith("platforms/") or "/platform/" in path or "wasm" in lower or "webassembly" in lower or "windowchromecompat" in lower:
        keys.append("platform_and_webassembly")
    if path.startswith("examples/"):
        keys.append("examples")
    if path.startswith(("tests/", ".github/")):
        keys.append("tests")
    if path.startswith("third_party/") or "license" in lower:
        keys.append("vendor_and_licenses")
    if path.endswith((".vert", ".frag", ".qsb", ".qrc", ".rcc")):
        keys.append("shader_and_resource")
    for key in keys:
        domains[key].append({"path": path, "bytes": int(blob["bytes"]), "sha256": blob["sha256"]})
document = {"repository": "calvinhxx/Fluent-Qt", "version": "1.13.2", "commit": metadata["commit"],
    "markdown_count": metadata["markdown_count"], "markdown_template_count": metadata["markdown_template_count"],
    "documents": docs, "component_and_umbrella_headers": headers, "header_category_hint_counts": dict(sorted(categories.items())),
    "table_rows_source_navigation_not_functional_denominator": True,
    "old_13_qml_exclusions_inherited": False, "full_parity": "not_verified", "upstream_executed": False}
build = {"repository": "calvinhxx/Fluent-Qt", "version": "1.13.2", "commit": metadata["commit"],
    "domains_complete_path_inventory": domains, "domain_counts": {key: len(value) for key, value in domains.items()},
    "domains_overlap_and_are_not_functional_denominator": True,
    "cmake_original_navigation": metadata["cmake_navigation"], "npm_manifests": metadata["npm_package_manifests"],
    "cargo_manifest_count": metadata["cargo_manifest_count"], "python_build_metadata": metadata["python_build_metadata"],
    "qt_xml_navigation": metadata["qt_xml_navigation"], "qml_navigation": metadata["qml_navigation"],
    "build_or_binding_or_qml_engine_executed": False, "source_subset_exclusions": [], "full_parity": "not_verified"}
document_sha = write("documentation-contract-navigation.json", document)
build_sha = write("build-domain-navigation.json", build)
print(json.dumps({"markdown_count": metadata["markdown_count"], "markdown_template_count": metadata["markdown_template_count"],
    "component_and_umbrella_header_count": len(headers), "domain_counts": build["domain_counts"],
    "documentation_navigation_sha256": document_sha, "build_domain_navigation_sha256": build_sha,
    "source_navigation_only": True, "functional_denominator": "not_established", "full_parity": "not_verified", "upstream_executed": False}, indent=2))
