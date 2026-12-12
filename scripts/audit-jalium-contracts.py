"""Verify complete build/document navigation and supplemental domains offline.

Candidates, authoring metadata and upstream documentation are not an Apex pass
denominator. XML/build/generator/compiled shaders/vendor binaries stay inert.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

assert __debug__
ROOT = next(parent for parent in Path(__file__).resolve().parents
    if (parent / "Cargo.toml").is_file() and (parent / "crates").is_dir())
FORMAL_ROOT = Path(__file__).resolve().parents[1]
BASE = FORMAL_ROOT / "evidence/parity/jalium"
OUT = BASE / "original-candidate"
CACHE = ROOT / "target/reference/jalium-inventory-proposed"
COMMIT = "73d582762a99e6eec320739b0c79d530aeab16ff"
SOURCE = CACHE / "repository-source" / ("Jalium.UI-" + COMMIT)
parser = argparse.ArgumentParser(description=__doc__)
args = parser.parse_args()
args.write = False
manifest_raw = (OUT / "repository-manifest.sha256").read_bytes()
assert sha256(manifest_raw).hexdigest() == "2ae36cfff538d1d6d05313af867c1e43777612bdb5407ff0ec1be1b26b34e1e6"
manifest = {line.split("  ", 1)[1]: line.split("  ", 1)[0] for line in manifest_raw.decode().splitlines()}
assert len(manifest) == 5491
metadata_raw = (OUT / "repository-metadata.json").read_bytes()
metadata = json.loads(metadata_raw)
assert metadata["repository"] == "VeryJokerJal/Jalium.UI" and metadata["commit"] == COMMIT
assert metadata["repository_file_count"] == len(manifest)
assert metadata["full_parity"] == "not_verified" and metadata["functional_denominator"] == "not_established"


def output(path, raw):
    destination = (OUT / path).resolve()
    assert destination.is_relative_to(OUT) and not destination.is_symlink()
    if args.write and not destination.exists():
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(raw)
    else:
        assert destination.read_bytes() == raw, path


def source(path):
    assert path in manifest
    raw = (SOURCE / path).read_bytes()
    assert sha256(raw).hexdigest() == manifest[path], path
    return raw


for name, key in (("markdown", "markdown_navigation"), ("project", "msbuild_xml_original_navigation"),
        ("cmake", "cmake_navigation"), ("npm", "npm_manifests")):
    for row in metadata[key]:
        assert sha256(source(row["path"])).hexdigest() == row["sha256"]
    assert len({row["path"] for row in metadata[key]}) == len(metadata[key])
assert {row["path"] for row in metadata["markdown_navigation"]} == {path for path in manifest if Path(path).suffix.lower() == ".md"}
assert {row["path"] for row in metadata["msbuild_xml_original_navigation"]} == {path for path in manifest
    if Path(path).suffix.lower() in (".csproj", ".vcxproj", ".props", ".targets", ".slnx", ".nuspec")}
assert {row["path"] for row in metadata["cmake_navigation"]} == {path for path in manifest if Path(path).name == "CMakeLists.txt" or Path(path).suffix.lower() == ".cmake"}
assert {row["path"] for row in metadata["npm_manifests"]} == {path for path in manifest if Path(path).name == "package.json"}
# Preserve the successful whole audit's original output. Its path-only vendor tag
# omitted `thirdparty/`; this separately recorded supplemental navigation fixes it.
vendor = [{"path": path, "sha256": manifest[path], "bytes": len(source(path))}
    for path in sorted(manifest) if any(part in ("thirdparty", "third_party", "third-party", "vendor") for part in path.lower().split("/"))]
for row in metadata["domains_complete_path_inventory"]["vendor"]:
    assert row["path"] in {entry["path"] for entry in vendor}
examples = [{"path": path, "sha256": manifest[path]} for path in sorted(manifest)
    if path.lower().startswith(("samples/", "examples/")) or "/sample" in path.lower() or "/example" in path.lower()]
json_paths = ["docs/css-authoring-inventory.json", "tools/Jalium.UI.ApiParity/namespace-map.json"]
declarations = []
for path in json_paths:
    raw = source(path)
    parsed = json.loads(raw)
    output("official-contract-source/" + path, raw)
    declarations.append({"path": path, "bytes": len(raw), "sha256": manifest[path],
        "document_original": parsed, "authoring_metadata_or_namespace_mapping_not_conformance_or_Apex_pass": True})
license_rows = []
for row in metadata["license_sources"]:
    raw = source(row["path"])
    output("official-contract-source/" + row["path"], raw)
    license_rows.append(row)
selected_docs = ["README.md", "docs/css-conformance.md", "docs/css-authoring.md", "tools/Jalium.UI.ApiParity/README.md"]
for path in selected_docs:
    output("official-contract-source/" + path, source(path))
projects = metadata["msbuild_xml_original_navigation"]
project_elements = Counter(node["tag"].rsplit("}", 1)[-1] for row in projects for node in row["elements"])
record = {"repository": metadata["repository"], "version": metadata["version"], "tag": metadata["tag"], "commit": COMMIT,
    "repository_manifest_sha256": sha256(manifest_raw).hexdigest(), "repository_metadata_sha256": sha256(metadata_raw).hexdigest(),
    "markdown_count": len(metadata["markdown_navigation"]), "markdown_navigation": metadata["markdown_navigation"],
    "project_count": len(projects), "csproj_count": sum(Path(row["path"]).suffix.lower() == ".csproj" for row in projects),
    "msbuild_elements_original_tag_counts": dict(sorted(project_elements.items())),
    "project_conditions_imports_properties_items_and_type_forwarders_not_evaluated": True,
    "all_projects_original_navigation": projects, "cmake_count": len(metadata["cmake_navigation"]),
    "cmake_navigation": metadata["cmake_navigation"], "npm_count": len(metadata["npm_manifests"]),
    "npm_navigation": metadata["npm_manifests"], "cargo_count": len(metadata["cargo_manifests"]),
    "supplemental_vendor_count": len(vendor), "supplemental_vendor_paths": vendor,
    "original_vendor_path_tag_count": len(metadata["domains_complete_path_inventory"]["vendor"]),
    "original_vendor_tag_incomplete_did_not_exclude_any_repository_blob": True,
    "supplemental_examples_navigation": examples, "declarations_original": declarations,
    "licenses_original_identity": license_rows,
    "official_api_parity_readme_retired_legacy_csv_no_current_end_to_end_gate": True,
    "source_and_document_identity_only": True, "api_candidates_include_internal_private_test_vendor_and_generated": True,
    "public_reachability_requires_assembly_target_conditions_and_macro_generator_resolution": "not_established",
    "upstream_executed": False, "functional_denominator": "not_established", "full_parity": "not_verified", "performance": "not_measured"}
raw = (json.dumps(record, indent=2, ensure_ascii=False) + "\n").encode()
output("official-contract-navigation.json", raw)
print(json.dumps({key: record[key] for key in ("repository", "version", "commit", "markdown_count", "project_count", "csproj_count",
    "cmake_count", "npm_count", "cargo_count", "supplemental_vendor_count", "original_vendor_path_tag_count",
    "official_api_parity_readme_retired_legacy_csv_no_current_end_to_end_gate", "functional_denominator", "full_parity")}, indent=2))
