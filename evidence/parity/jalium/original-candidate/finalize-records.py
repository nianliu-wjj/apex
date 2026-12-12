"""Create final fixed navigation/history records once; no builds or networking."""
from hashlib import sha256
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent
assert not (OUT / "inventory.json").exists(), "never refresh fixed final records"


def put(name, value):
    path = OUT / name
    assert not path.exists()
    path.write_bytes((json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode())


checks = []
for path in sorted((OUT / "checks").glob("*.json")):
    check = json.loads(path.read_bytes())
    if "script" not in check:
        continue
    for stream in ("stdout", "stderr"):
        raw = path.with_suffix("." + stream + ".raw").read_bytes()
        assert len(raw) == check[stream + "_bytes"] and sha256(raw).hexdigest() == check[stream + "_sha256"]
    checks.append({"path": path.relative_to(OUT).as_posix(), "bytes": path.stat().st_size,
        "sha256": sha256(path.read_bytes()).hexdigest(), "script": check["script"], "script_sha256": check["script_sha256"],
        "exit_code": check["exit_code"]})
comparisons = []
for first, second in (("whole-corrected", "whole-default"), ("package-first", "package-default"), ("contracts-first", "contracts-default")):
    for stream in ("stdout", "stderr"):
        first_raw = (OUT / "checks" / (first + "." + stream + ".raw")).read_bytes()
        second_raw = (OUT / "checks" / (second + "." + stream + ".raw")).read_bytes()
        assert first_raw == second_raw
        comparisons.append({"first": first + "." + stream + ".raw", "second": second + "." + stream + ".raw",
            "bytes": len(first_raw), "sha256": sha256(first_raw).hexdigest(), "equal_bytes": True})
put("readonly-byte-comparisons.json", {"comparisons": comparisons, "all_equal": True,
    "review_capture_is_distinct_command_not_compared_as_equivalent_stdout": True})
first = json.loads((OUT / "checks/whole-first.json").read_bytes())
assert first["exit_code"] == 4294967295 and first["stdout_bytes"] == first["stderr_bytes"] == 0
put("checks/whole-first-stop.json", {"observed_first_audit_pid": 2932, "observed_wrapper_pid": 37332,
    "observed_scanner_cpu_seconds_before_stop": 500.5,
    "read_only_query": "Get-CimInstance Win32_Process -Filter 'ProcessId = 2932'",
    "pre_stop_asserted": ["selected PID exists", "CommandLine contains exact owned audit-jalium.py absolute path", "CommandLine contains --write --extract"],
    "pre_stop_parent_process_id_asserted": False,
    "observed_wrapper_and_child_association_was_not_a_separate_parent_id_precondition": True,
    "stopped_only_the_returned_matching_owned_process": True,
    "termination_command": "Stop-Process -Id $scannerProcess.ProcessId -ErrorAction Stop",
    "reason": "local inherited C++ lexical scanner substring/splitlines quadratic work; no upstream process executed",
    "original_check": "checks/whole-first.json", "actual_child_returncode": first["exit_code"],
    "actual_stdout_bytes": 0, "actual_stderr_bytes": 0, "success_or_timeout_not_claimed": True,
    "other_python_cargo_rustc_or_service_processes_not_operated": True,
    "record_kind": "explicit retrospective method note; original subprocess streams remain in the original check"})
put("exploration-history.json", {"record_kind": "manual tool transcript method notes, not original subprocess raw streams",
    "notes": [
        "Exploratory rg used nonexistent apex-devtools; corrected to apex-inspector.",
        "Exploratory table paths widgets/table.rs and data_grid.rs were nonexistent; corrected to src/table.rs, datagrid.rs and widgets/views_v2.rs.",
        "Exploratory runtime frame_requester.rs and hot_swap.rs were nonexistent; corrected to desktop.rs and hotswap.rs.",
        "A literal *.rs path passed to rg on Windows was invalid; subsequent searches used actual directories/globs.",
        "Exploratory Python project display failed under GBK for a copyright symbol; subsequent display used JSON ensure_ascii. Source bytes were unchanged."],
    "missing_process_raw_streams_not_fabricated": True,
    "acquisition_nuget_and_audit_failures_are_separately_preserved_exact_raw": True})
tree = json.loads((OUT / "repository-tree-identity.json").read_bytes())
metadata = json.loads((OUT / "repository-metadata.json").read_bytes())
contracts = json.loads((OUT / "official-contract-navigation.json").read_bytes())
review = json.loads((OUT / "source-review.json").read_bytes())
package = json.loads((OUT / "package-review.json").read_bytes())
put("inventory.json", {"repository": metadata["repository"], "version": metadata["version"], "tag": metadata["tag"],
    "commit": metadata["commit"], "git_tree": metadata["tree"], "annotated_tag_sha1": tree["annotated_tag"]["object_sha1"],
    "acceptance_as_of_date": "2026-12-11", "full_repository_file_count": metadata["repository_file_count"],
    "full_repository_uncompressed_bytes": metadata["repository_uncompressed_bytes"], "all_git_tree_objects": metadata["git_tree_object_count"],
    "archive_bytes": metadata["archive_bytes"], "archive_sha256": metadata["archive_sha256"],
    "source_classification_counts": metadata["source_classification_counts"], "csproj_count": metadata["csproj_count"],
    "msbuild_solution_manifest_count": metadata["msbuild_solution_manifest_count"], "cmake_count": metadata["cmake_file_count"],
    "npm_count": metadata["npm_manifest_count"], "cargo_count": metadata["cargo_manifest_count"],
    "jalxaml_count": metadata["markup_source_count"], "markdown_count": metadata["markdown_count"], "license_count": metadata["license_file_count"],
    "public_api_lexical_candidates": metadata["public_api_candidate_count"], "lexical_candidates_are_not_functional_denominator": True,
    "supplemental_vendor_count": contracts["supplemental_vendor_count"], "original_whole_vendor_path_tag_count": contracts["original_vendor_path_tag_count"],
    "selected_behavior_groups": len(review["selected_behavior_groups"]), "source_review_files": len(review["source_files"]),
    "source_review_apex_files": sum(row["project"] == "apex" for row in review["source_files"]),
    "source_review_jalium_files": sum(row["project"] == "jalium" for row in review["source_files"]), "source_review_sites": len(review["sites"]),
    "apex_git_head_at_capture": review["apex_git_head"], "apex_source_is_dirty_snapshot": review["apex_source_is_dirty_snapshot"],
    "nuget_package_bytes": package["package_bytes"], "nuget_package_sha256": package["package_sha256"],
    "nuget_explicit_vcs_commit_match": package["explicit_catalog_and_nuspec_vcs_commit_equal"],
    "nuget_metapackage_not_entire_repository_or_all_dependency_binaries": True,
    "original_checks": checks, "first_whole_failed_and_nuget_utf8_failure_preserved": True,
    "identities": {name: {"bytes": len(raw), "sha256": sha256(raw).hexdigest()}
        for name in ("repository-manifest.sha256", "repository-git-blobs.tsv", "repository-metadata.json", "public-api-candidates.tsv",
            "official-contract-navigation.json", "package-review.json", "source-review.json") for raw in [(OUT / name).read_bytes()]},
    "source_archive_identity_status": "whole_repository_all_git_trees_and_zip_blobs_verified",
    "public_api_reachability_and_functional_denominator": "not_established", "full_parity": "not_verified",
    "performance": "not_measured", "upstream_executed": False, "production_cargo_native_or_commit_performed": False})
print(json.dumps({"status": "final_navigation_records_created_once", "check_records": len(checks),
    "byte_comparisons": len(comparisons), "source_review_files": len(review["source_files"]),
    "source_review_sites": len(review["sites"]), "full_parity": "not_verified"}, indent=2))
