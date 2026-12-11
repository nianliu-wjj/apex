"""Read-only selected MirUI source-review consistency; does not execute Apex or upstream UI."""
import argparse
import importlib.util
import json
from pathlib import Path

AUDIT_PATH = Path(__file__).with_name("audit-mirui.py")
spec = importlib.util.spec_from_file_location("mirui_fixed_identity", AUDIT_PATH)
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


def verify(root, source="worktree"):
    result = audit.verify(root, source)
    reader = audit.Reader(root, source)
    review = json.loads(reader.read("semantic-review.json"))
    tree = json.loads(reader.read("official/objects/complete-tree.json"))
    files = {row["path"] for row in tree["tree"] if row["type"] == "blob"}
    for family in review["remaining_review_families"]:
        audit.require(family["semantic_review"] == "pending" and family["apex_implementation"] == "pending"
                      and family["acceptance"] == "not_verified", "family falsely claims acceptance")
        for row in family["verified_source_paths"]:
            count = sum(name == row["path"] or name.startswith(row["path"] + "/") for name in files)
            audit.require(count == row["source_file_count"] and count > 0, "review family source path differs")
    cases = {item["id"]: item for item in review["selected_contracts"]}
    audit.require(set(cases) == {"fixed-q24-8", "ecs-scheduling-access", "audio-mixer", "painted-damage-baseline",
                                "mrvm-validation", "schema-abi"}, "selected contract identities differ")
    fixed = cases["fixed-q24-8"]["prepared_independent_cases"]
    audit.require(fixed[0]["expected_bits"] == 128 and fixed[1]["expected_bits"] == -85
                  and fixed[2]["expected_to_int"] == -1 and fixed[2]["expected_trunc_to_int"] == 0,
                  "independent fixed-point fixtures differ")
    audit.require(cases["painted-damage-baseline"]["prepared_independent_cases"][-1]["expected_baseline_pixel_bounds"]
                  == [10, 20, 26, 36], "painted baseline fixture differs")
    audit.require(review["exclusions_apply_only_to"] == "features exclusively implementing those four targets/formats"
                  and review["shared_no_std_generic_assets_vm_language_live_functions"] == "remain in scope",
                  "exclusion scope expanded")
    return {**result, "selected_contract_count": len(cases), "open_review_family_count": len(review["remaining_review_families"]),
            "review_consistency_verified": True, "upstream_or_apex_behavior_tests_executed": False}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--source", choices=("worktree", "index", "head"), default="worktree")
    args = parser.parse_args()
    print(json.dumps(verify(args.root, args.source), indent=2))
