"""Verify/copy original official declared contracts; default is read-only/offline.

These upstream inventories provide explicit source navigation. Their counts are
neither an automatically complete Apex feature denominator nor acceptance.
"""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path

ROOT = next(parent for parent in Path(__file__).resolve().parents
    if (parent / "Cargo.toml").is_file() and (parent / "crates").is_dir())
FORMAL_ROOT = Path(__file__).resolve().parents[1]
OUT = FORMAL_ROOT / "evidence/parity/fluent-qt"
RAW = OUT / "original-candidate"
CACHE = ROOT / "target/reference/fluent-qt-inventory-proposed"
SOURCE = CACHE / "repository-source/Fluent-Qt-33ab5725a2dfbf78f75971d55b6495f8491afd5c"
assert Path(__file__).resolve() == FORMAL_ROOT / "scripts/audit-fluent-qt-contracts.py"
assert sha256((OUT / "repository-manifest.sha256").read_bytes()).hexdigest() == "fc297a893e28f323fbb484348e34880df0ac3114b6c4ad704746bea638469db0"
with (OUT / "repository-git-blobs.tsv").open(encoding="utf-8", newline="") as handle:
    blobs = {row["path"]: row for row in csv.DictReader(handle, delimiter="\t")}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true")
args = parser.parse_args()
NAMES = (
    "bindings/pyside6/api-manifest.json", "bindings/pyside6/wheel-matrix.json",
    "docs/development/accessibility-inventory.json", "docs/development/component-api-policy.json",
    "docs/development/visual-evidence-inventory.json", "site/api/catalog.json",
    "docs/ai/generated/fluentqt-ai-catalog.json", "docs/ai/fluentqt-ai-catalog.schema.json",
    "app/assets/playgrounds/components.json", "tools/onboarding/blocks/manifest.json",
    "tools/onboarding/starters/manifest.json", "docs/architecture/inspector-report.schema.json",
)


def save(path, raw):
    destination = (OUT / path).resolve()
    assert destination.is_relative_to(OUT) and not destination.is_symlink()
    if args.write and not destination.exists():
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(raw)
    else:
        assert destination.read_bytes() == raw, "do not refresh original declared contract bytes"


sources = []
for name in NAMES:
    location = SOURCE / name
    assert location.resolve().is_relative_to(SOURCE) and not location.is_symlink()
    raw = location.read_bytes()
    assert name in blobs and len(raw) == int(blobs[name]["bytes"]) and sha256(raw).hexdigest() == blobs[name]["sha256"]
    value = json.loads(raw)
    counts = {key: len(entry) for key, entry in value.items() if isinstance(entry, (list, dict))} if isinstance(value, dict) else {"root_array": len(value)}
    methods = value.get("methods", {}) if isinstance(value, dict) else {}
    method_names = sum(len(entry) for entry in methods.values()) if isinstance(methods, dict) and all(isinstance(entry, list) for entry in methods.values()) else None
    output_path = "official-contract-sources/" + name
    save(output_path, raw)
    sources.append({"path": name, "archived_raw_path": output_path, "bytes": len(raw), "sha256": sha256(raw).hexdigest(),
        "git_blob_sha1": blobs[name]["git_blob_sha1"], "root_kind": type(value).__name__,
        "schema_version": value.get("schema_version") if isinstance(value, dict) else None,
        "api_version": value.get("api_version") if isinstance(value, dict) else None,
        "top_level_collection_counts": counts, "declared_method_names_count_if_flat_lists": method_names,
        "top_level_keys": list(value) if isinstance(value, dict) else [],
        "official_declared_source_navigation_not_automatic_complete_feature_denominator": True})
record = {"repository": "calvinhxx/Fluent-Qt", "version": "1.13.2",
    "commit": "33ab5725a2dfbf78f75971d55b6495f8491afd5c", "source_count": len(sources), "sources": sources,
    "raw_sources_preserved_byte_for_byte": True, "json_parsing_only_no_generator_executed": True,
    "catalog_components_public_headers_binding_classes_routes_playgrounds_are_distinct_overlapping_domains": True,
    "functional_denominator": "not_established", "full_parity": "not_verified", "upstream_executed": False}
raw_record = (json.dumps(record, indent=2, ensure_ascii=False) + "\n").encode()
save("official-declared-contracts.json", raw_record)
print(json.dumps({"source_count": len(sources), "source_total_bytes": sum(row["bytes"] for row in sources),
    "declared_contract_navigation_sha256": sha256(raw_record).hexdigest(),
    "source_collection_counts": {row["path"]: row["top_level_collection_counts"] for row in sources},
    "functional_denominator": "not_established", "full_parity": "not_verified", "upstream_executed": False}, indent=2))
