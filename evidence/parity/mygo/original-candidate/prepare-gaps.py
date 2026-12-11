"""Write a first sourced gap selection; not a function denominator."""
from hashlib import sha256
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent
review = json.loads((OUT / "source-review.json").read_bytes())
names = {
    "M01": "application-owned full-document UTF-16 native text client",
    "M02": "composited mixed WebView and native keyboard/scroll boundary",
    "M03": "generated typed page service bridge with page lifetime/stream cancellation",
    "M04": "general shader compiler and shared CPU/GPU program semantics",
    "M05": "actual audio decoding/output and OS video source/playback pipeline",
    "M06": "real installers/packages/signing and release install/restart workflow",
    "M07": "mobile package/device and browser canvas/DOM runtime",
    "M08": "native assistive-technology contracts and announcement dispatch verification",
}
groups = []
for group, name in names.items():
    sites = [row for row in review["sites"] if row["group"] == group]
    assert {row["project"] for row in sites} == {"mygo", "apex"}
    groups.append({"id": group, "contract": name,
        "status": "native_contract_not_verified_existing_accessibility_is_not_missing" if group == "M08" else "selected_implementation_gap_not_complete_scope",
        "source_locations": [{key: row[key] for key in ("project", "path", "anchor", "anchor_line", "start_line", "end_line", "excerpt_canonical_lf_sha256")} for row in sites],
        "detail": "apex-map.md", "behavior_tested": False})
record = {"commit": review["mygo_commit"], "source_review_sha256": sha256((OUT / "source-review.json").read_bytes()).hexdigest(),
    "documentation_contract_index_sha256": sha256((OUT / "documentation-contract-index.json").read_bytes()).hexdigest(),
    "scope": "eight selected sourced gap/verification groups, not full functional denominator",
    "groups": groups, "function_denominator": "not_established", "full_parity": "not_verified", "performance": "not_measured",
    "complete_pass_streak": 0, "required_pass_streak": 3,
    "upstream_executed": False, "cargo_executed": False, "native_executed": False}
destination = OUT / "gaps.json"
assert not destination.exists()
destination.write_bytes((json.dumps(record, ensure_ascii=False, indent=2) + "\n").encode())
print({"selected_groups": len(groups), "sourced_sites": sum(len(row["source_locations"]) for row in groups), "full_parity": "not_verified"})
