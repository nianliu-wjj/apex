"""Validate VIVA/Apex source locations offline; --write restores immutable archived bytes.

This validates source identity and navigation only. It does not execute or certify
VIVA/Apex behavior, tests, native backends, security mechanisms or frame rates.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path

assert __debug__, "do not disable validation with -O"
ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "evidence/parity/viva"
CACHE = ROOT / "target/reference/viva-inventory-proposed"
ORIGINAL = OUT / "original-candidate"
assert Path(__file__).resolve() == ROOT / "scripts/audit-viva-review.py"
COMMIT = "92ab4d138411f2c306450e58c820b96bfad12473"
VIVA = CACHE / "repository-source" / f"viva-{COMMIT}"
SNAPSHOT = OUT / "apex-source-snapshot"
REVIEW = OUT / "source-review.json"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--write", action="store_true", help="restore missing original snapshot bytes; never resample or refresh a stale review")
args = parser.parse_args()



def canonical(raw):
    return raw.replace(b"\r\n", b"\n")


def digest(raw):
    return {"bytes": len(raw), "sha256": sha256(raw).hexdigest(), "canonical_lf_sha256": sha256(canonical(raw)).hexdigest()}


REVIEW_SHA256 = "23b9e25f6523dcdffd580b88f2ab28e16e8c82c2138444caeeffa87135b09004"
original_review = (ORIGINAL / "source-review.json").read_bytes()
assert sha256(original_review).hexdigest() == REVIEW_SHA256
if args.write:
    # Only restore missing immutable archived bytes; never sample current sources.
    original_record = json.loads(original_review)
    for entry in original_record["source_files"]:
        if entry["project"] != "apex":
            continue
        destination = (SNAPSHOT / entry["path"]).resolve()
        assert destination.is_relative_to(SNAPSHOT) and not destination.is_symlink()
        raw = (ORIGINAL / "apex-source-snapshot" / entry["path"]).read_bytes()
        assert sha256(raw).hexdigest() == entry["sha256"]
        destination.parent.mkdir(parents=True, exist_ok=True)
        if destination.exists():
            assert destination.read_bytes() == raw
        else:
            destination.write_bytes(raw)
    if REVIEW.exists():
        assert REVIEW.read_bytes() == original_review
    else:
        REVIEW.write_bytes(original_review)
assert REVIEW.read_bytes() == original_review
record = json.loads(REVIEW.read_bytes())
assert record["viva_commit"] == COMMIT and record["full_parity"] == "not_verified"
assert sha256((OUT / "source-manifest.sha256").read_bytes()).hexdigest() == record["viva_source_manifest_sha256"]
raw_differences = []
for entry in record["source_files"]:
    root = VIVA if entry["project"] == "viva" else ROOT
    current = (root / entry["path"]).read_bytes()
    assert sha256(canonical(current)).hexdigest() == entry["canonical_lf_sha256"], f"semantic source review stale: {entry['project']}:{entry['path']}"
    if sha256(current).hexdigest() != entry["sha256"]:
        assert entry["project"] == "apex", "official VIVA source raw bytes changed"
        raw_differences.append(entry["path"])
    if entry["project"] == "apex":
        saved = (SNAPSHOT / entry["path"]).read_bytes()
        assert digest(saved) == {key: entry[key] for key in ("bytes", "sha256", "canonical_lf_sha256")}
        assert canonical(saved) == canonical(current)
for site in record["sites"]:
    root = VIVA if site["project"] == "viva" else ROOT
    lines = canonical((root / site["path"]).read_bytes()).decode().splitlines(keepends=True)
    assert site["anchor"] in lines[site["anchor_line"] - 1]
    excerpt = "".join(lines[site["start_line"] - 1:site["end_line"]])
    assert excerpt == site["excerpt"]
    assert sha256(excerpt.encode()).hexdigest() == site["excerpt_canonical_lf_sha256"]
print(json.dumps({"status": record["status"], "source_file_count": len(record["source_files"]),
    "source_site_count": len(record["sites"]), "apex_git_head_at_capture": record["apex_git_head"],
    "apex_source_is_dirty_snapshot": record["apex_source_is_dirty_snapshot"],
    "canonical_only_checkout_differences": raw_differences,
    "source_review_sha256": sha256(REVIEW.read_bytes()).hexdigest(), "full_parity": "not_verified"}, indent=2))
