"""First-generation complete source inventory writer; candidates are not semantic parity claims."""
import argparse
from collections import Counter
import csv
from hashlib import sha1, sha256
import importlib.util
from io import StringIO
import json
from pathlib import Path
import re
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MACRO_CALL = re.compile(r"\b([A-Za-z_][A-Za-z_0-9]*)!\s*[\[({]")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def write(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as output:
        json.dump(value, output, indent=2, ensure_ascii=False)
        output.write("\n")


def old_ledger():
    document = ROOT / "docs/COVERAGE-LEDGERS.md"
    text = document.read_text(encoding="utf-8")
    section = text[text.index("## 11. mirui"):]
    rows = []
    excluded = {"MIRUI-01": "bare-metal MCU only", "MIRUI-26": "NuttX only",
                "MIRUI-36": "MIRX format only", "MIRUI-39": "ESP32 only"}
    for line in section.splitlines():
        if line.startswith("| MIRUI-"):
            columns = [part.strip() for part in line.strip("|").split("|")]
            rows.append({"id": columns[0], "capability_lead": columns[1],
                "legacy_upstream_evidence": columns[3], "legacy_apex_location": columns[4],
                "status": "excluded_user_scope" if columns[0] in excluded else "pending_current_source_semantic_review",
                "exclusion": excluded.get(columns[0]), "legacy_readme_version_is_not_current_identity": True})
    require(len(rows) == 40 and len({row["id"] for row in rows}) == 40, "legacy MirUI ledger changed or is incomplete")
    return {"document": str(document.relative_to(ROOT)), "document_sha256": sha256(document.read_bytes()).hexdigest(),
            "rows": rows, "shared_no_std_or_assets_are_not_excluded": True}


def audit(acquisition, output):
    selection = json.loads((acquisition / "discovery/selection.json").read_bytes())
    tree = json.loads((acquisition / "objects/complete-tree.json").read_bytes())
    manifest = json.loads((acquisition / "archive/source-manifest.json").read_bytes())
    source = acquisition / "archive/repository-source"
    require(selection["commit"] == tree["commit"] == manifest["commit"] and tree["root_tree"] == manifest["root_tree"],
            "metadata/Git/archive source identity differs")
    require(manifest["every_git_blob_sha1_verified"] is True and manifest["full_repository_identity"] is True,
            "full official repository source identity is incomplete")
    expected = {row["path"]: row for row in manifest["files"]}
    require(len(expected) == len(manifest["files"]) == tree["blob_count"], "source manifest count differs")
    observed = {str(path.relative_to(source)).replace("\\", "/") for path in source.rglob("*") if path.is_file()}
    require(observed == set(expected), "extracted source file set differs from complete manifest")
    scanner_path = ROOT / "scripts/audit-gpui.py"
    spec = importlib.util.spec_from_file_location("mirui_existing_rust_candidate_scanner", scanner_path)
    scanner = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(scanner)
    scanner.self_check()
    output.mkdir(parents=True, exist_ok=False)
    candidate_output = StringIO(newline="")
    writer = csv.writer(candidate_output, delimiter="\t", lineterminator="\n")
    writer.writerow(scanner.HEADER)
    counts, extensions = Counter(), Counter()
    packages, licenses, docs_and_fixtures = [], [], []
    for name, record in sorted(expected.items()):
        raw = (source / name).read_bytes()
        require(len(raw) == record["bytes"] and sha256(raw).hexdigest() == record["sha256"], f"source SHA256 differs: {name}")
        require(sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest() == record["git_sha1"], f"source Git SHA1 differs: {name}")
        extensions[Path(name).suffix or "[none]"] += 1
        if name.endswith(".rs"):
            text = raw.decode("utf-8")
            lines = text.splitlines()
            rows = scanner.rust_candidates(text)
            for match in MACRO_CALL.finditer(scanner.mask_rust(text)):
                line = text.count("\n", 0, match.start()) + 1
                rows.append((line, "macro-call-source", match[1], "review", lines[line - 1].strip()))
            for line, kind, symbol, visibility, snippet in sorted(set(rows)):
                writer.writerow((name, record["sha256"], line, kind, symbol, visibility, snippet))
                counts[kind] += 1
        if name.endswith("Cargo.toml"):
            cargo = tomllib.loads(raw.decode("utf-8"))
            packages.append({"path": name, "source_sha256": record["sha256"], "manifest": cargo,
                             "semantic_review": "pending; inherited workspace declarations preserved without executing Cargo"})
            for feature, values in sorted(cargo.get("features", {}).items()):
                writer.writerow((name, record["sha256"], 1, "cargo-feature", feature, "review", repr(values)))
                counts["cargo-feature"] += 1
        base = Path(name).name.upper()
        if base.startswith(("LICENSE", "COPYING", "NOTICE")) or "/licenses/" in name.lower():
            licenses.append({"path": name, "source_sha256": record["sha256"], "bytes": record["bytes"],
                             "text": raw.decode("utf-8", errors="replace")})
        if (name.endswith(".md") or "/tests/" in name or "/fixtures/" in name or "/examples/" in name
                or re.search(r"(?:^|/)test[^/]*\.rs$", name)):
            docs_and_fixtures.append({"path": name, "source_sha256": record["sha256"], "bytes": record["bytes"]})
    (output / "public-api-candidates.tsv").write_bytes(candidate_output.getvalue().encode())
    write(output / "packages-features-licenses.json", {"packages": packages, "licenses": licenses,
        "scope": "all fixed repository manifests/features and named license files; not package-license legal validation"})
    write(output / "docs-tests-fixtures.json", docs_and_fixtures)
    write(output / "legacy-capability-leads.json", old_ledger())
    inventory = {"repository": selection["repository"], "version": selection["tag"], "commit": selection["commit"],
        "tree": tree["root_tree"], "file_count": len(expected), "total_source_bytes": sum(row["bytes"] for row in expected.values()),
        "extensions": dict(extensions), "candidate_counts": dict(counts), "package_manifest_count": len(packages),
        "license_file_count": len(licenses), "docs_tests_fixture_count": len(docs_and_fixtures),
        "scanner": {"path": str(scanner_path.relative_to(ROOT)), "sha256": sha256(scanner_path.read_bytes()).hexdigest()},
        "whole_source_git_sha1_and_sha256_verified": True, "exclusions": ["bare-metal MCU", "NuttX", "ESP32", "MIRX format"],
        "other_shared_or_desktop_web_runtime_features": "all remain in scope",
        "api_candidate_limit": "lexical candidates; accessibility through modules/macros/cfg and behavior need source review",
        "feature_coverage": "not_verified", "performance_acceptance": None, "cargo_or_upstream_executed": False}
    write(output / "inventory.json", inventory)
    print(json.dumps(inventory, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--acquisition", type=Path, default=HERE / "acquisition")
    parser.add_argument("--output", type=Path, default=HERE / "source-audit")
    args = parser.parse_args()
    require(args.acquisition.resolve().is_relative_to(HERE) and args.output.resolve().is_relative_to(HERE), "audit paths escaped target")
    audit(args.acquisition, args.output)
