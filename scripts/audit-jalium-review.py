"""Read-only verification of the immutable dirty Apex/Jalium source review.

Exact archived bytes are checked separately from CRLF/LF-equivalent current Apex
files. A real source change invalidates this review; never resample to fix it.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path

assert __debug__
ROOT = next(parent for parent in Path(__file__).resolve().parents
    if (parent / "Cargo.toml").is_file() and (parent / "crates").is_dir())
FORMAL_ROOT = Path(__file__).resolve().parents[1]
BASE = FORMAL_ROOT / "evidence/parity/jalium"
OUT = BASE / "original-candidate"
CACHE = ROOT / "target/reference/jalium-inventory-proposed"
COMMIT = "73d582762a99e6eec320739b0c79d530aeab16ff"
SOURCE = CACHE / "repository-source" / ("Jalium.UI-" + COMMIT)
REVIEW_SHA256 = "6f91b99dfd2dba92d1cdb8a1fd932374ab092305bad490f17a6cc6ca1ab80a1a"
parser = argparse.ArgumentParser(description=__doc__)
choice = parser.add_mutually_exclusive_group()
choice.add_argument("--current-snapshot", action="store_true", help="verify independently captured second review against the current worktree")
choice.add_argument("--snapshot-only", action="store_true", help="verify historical archived bytes only; explicitly do not certify the current worktree")
args = parser.parse_args()
if args.current_snapshot:
    OUT = BASE / "current-review"
    REVIEW_SHA256 = "123bfced20d0e76d4b3a22b69b354155c517743c68cc5e075231da5ef5b4e896"


def canonical(raw):
    return raw.replace(b"\r\n", b"\n")


raw_review = (OUT / "source-review.json").read_bytes()
assert sha256(raw_review).hexdigest() == REVIEW_SHA256
record = json.loads(raw_review)
assert record["repository"] == "VeryJokerJal/Jalium.UI" and record["version"] == "26.11.2"
assert record["jalium_commit"] == COMMIT and record["functional_denominator"] == "not_established"
assert record["full_parity"] == "not_verified" and not record["upstream_executed"]
assert sha256((OUT / "repository-manifest.sha256").read_bytes()).hexdigest() == record["jalium_source_manifest_sha256"]
assert sha256((OUT / "apex-git-status-before-review.raw").read_bytes()).hexdigest() == record["apex_status_before_sha256"]
assert sha256((OUT / "apex-git-status-after-review.raw").read_bytes()).hexdigest() == record["apex_status_after_sha256"]
assert (OUT / "apex-git-head-at-review.raw").read_text().strip() == record["apex_git_head"]
contents, raw_checkout_differences = {}, []
for row in record["source_files"]:
    base = OUT / ("official-review-source" if row["project"] == "jalium" else "apex-source-snapshot")
    path = (base / row["path"]).resolve()
    assert path.is_relative_to(base) and not path.is_symlink()
    raw = path.read_bytes()
    assert len(raw) == row["bytes"] and sha256(raw).hexdigest() == row["sha256"]
    assert sha256(canonical(raw)).hexdigest() == row["canonical_lf_sha256"]
    contents[row["project"], row["path"]] = raw
    if not args.snapshot_only:
        current_base = SOURCE if row["project"] == "jalium" else ROOT
        current = (current_base / row["path"]).read_bytes()
        assert sha256(canonical(current)).hexdigest() == row["canonical_lf_sha256"], "semantic review stale: " + row["path"]
        if sha256(current).hexdigest() != row["sha256"]:
            assert row["project"] == "apex", "official source raw bytes changed"
            raw_checkout_differences.append(row["path"])
for site in record["sites"]:
    lines = canonical(contents[site["project"], site["path"]]).decode("utf-8-sig").splitlines(keepends=True)
    matches = [n for n, line in enumerate(lines, 1) if site["anchor"] in line]
    assert matches == site["anchor_matching_lines"]
    assert site["anchor_line"] == matches[site["selected_occurrence"]]
    excerpt = "".join(lines[site["start_line"] - 1:site["end_line"]])
    assert excerpt == site["excerpt"] and sha256(excerpt.encode()).hexdigest() == site["excerpt_canonical_lf_sha256"]
for group in record["selected_behavior_groups"]:
    assert group["acceptance_status"] == "not_verified" and not group["is_full_feature_denominator"]
    assert all(record["sites"][index]["group"] == group["id"] for index in group["site_indices"])
rea = record["rea"]
raw_rea = (OUT / "rea-source-snapshot" / rea["path"]).read_bytes()
assert len(raw_rea) == rea["raw_bytes"] and sha256(raw_rea).hexdigest() == rea["raw_sha256"]
assert sha256(canonical(raw_rea)).hexdigest() == rea["canonical_lf_sha256"]
excerpt = b"".join(canonical(raw_rea).splitlines(keepends=True)[rea["excerpt_start_line"] - 1:rea["excerpt_end_line"]])
assert excerpt == (OUT / "rea-jalium-lead-excerpt.md").read_bytes()
assert sha256(excerpt).hexdigest() == rea["excerpt_sha256"]
print(json.dumps({"status": record["status"], "source_file_count": len(record["source_files"]),
    "apex_source_file_count": sum(row["project"] == "apex" for row in record["source_files"]),
    "jalium_source_file_count": sum(row["project"] == "jalium" for row in record["source_files"]),
    "source_site_count": len(record["sites"]), "selected_behavior_groups": len(record["selected_behavior_groups"]),
    "apex_git_head_at_capture": record["apex_git_head"], "apex_source_is_dirty_snapshot": record["apex_source_is_dirty_snapshot"],
    "current_source_verified": not args.snapshot_only, "canonical_only_checkout_differences": raw_checkout_differences,
    "source_review_sha256": REVIEW_SHA256, "functional_denominator": "not_established", "full_parity": "not_verified"}, indent=2))
