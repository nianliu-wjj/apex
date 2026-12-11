"""Audit owned source identities and preserved checks without Cargo or native UI."""

from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CHECKS = HERE / "checks"


def file_identity(path):
    data = path.read_bytes()
    return {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def test_totals(folder):
    text = (folder / "stdout.log").read_text(encoding="utf-8", errors="replace")
    results = re.findall(
        r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored; "
        r"(\d+) measured; (\d+) filtered out", text
    )
    counts = [tuple(map(int, item)) for item in results]
    return {"targets": len(counts), **dict(zip(
        ["passed", "failed", "ignored", "measured", "filtered_out"],
        map(sum, zip(*counts)) if counts else [0] * 5
    ))}


started = datetime.now(timezone.utc).isoformat()
folder = CHECKS / "018-evidence-integrity"
folder.mkdir(exist_ok=False)
checks = []


def require(name, condition):
    checks.append({"name": name, "passed": bool(condition)})


sources = json.loads((HERE / "source-final.json").read_text(encoding="utf-8"))
require("eight_owned_source_paths", len(sources) == 8)
for source in sources:
    name = source["path"]
    for origin, path in [("working", ROOT / name), ("frozen", HERE / "source-final" / name)]:
        data = path.read_bytes()
        require(f"{origin}:{name}:raw", len(data) == source["bytes"] and
                hashlib.sha256(data).hexdigest() == source["sha256"])
        normalized = data.replace(b"\r\n", b"\n")
        require(f"{origin}:{name}:lf", len(normalized) == source["lf_bytes"] and
                hashlib.sha256(normalized).hexdigest() == source["lf_sha256"])

reference = json.loads((HERE / "reference/identity.json").read_text(encoding="utf-8"))
for item in reference["files"]:
    actual = file_identity(HERE / "reference" / item["path"])
    require(f"reference:{item['path']}", actual == {"bytes": item["bytes"], "sha256": item["sha256"]})
contract = json.loads((HERE / "reference-contract.json").read_text(encoding="utf-8"))
require("reference_call_replay_identity", contract["source_sha256"] == reference["files"][0]["sha256"])
require("reference_call_replay_eight_cases", len(contract["cases"]) == 8)
require("reference_call_replay_frozen_bytes", file_identity(HERE / "reference-contract.json")["sha256"] ==
        "f5d8c9294cb5da9ccfe3dd591970c5359a023b784dbedb83ca12eff7b51b17f8")

expected_exits = {
    "002-fmt": 0, "003-watermark": 101, "004-watermark": 101,
    "005-watermark": 101, "006-watermark": 0, "007-old-caller": 0,
    "008-components-all": 101, "009-clippy": 101, "010-fmt": 0,
    "011-clippy": 0, "012-apex-app-all": 0, "013-token-linter": 0,
    "014-components-all": 0, "015-clippy": 0, "016-fmt-check": 0,
    "017-apex-app-all": 0,
}
records = []
for label, expected in expected_exits.items():
    location = CHECKS / label
    result = json.loads((location / "result.json").read_text(encoding="utf-8"))
    require(f"{label}:raw_exit", result["exit_code"] == expected and
            int((location / "exit.txt").read_text()) == expected)
    require(f"{label}:separate_raw_streams", (location / "stdout.log").is_file() and
            (location / "stderr.log").is_file())
    totals = test_totals(location)
    records.append({"label": label, "command": result["command"],
                    "started_utc": result["started_utc"], "finished_utc": result["finished_utc"],
                    "exit_code": result["exit_code"], "source_changed": result["source_changed"],
                    "test_totals": totals, "result_path": f"checks/{label}/result.json"})
    if label in {"013-token-linter", "014-components-all", "015-clippy", "016-fmt-check", "017-apex-app-all"}:
        require(f"{label}:source_stable", result["source_changed"] is False)
        for side in ["source_before", "source_after"]:
            identities = {item["path"]: item for item in result[side]}
            require(f"{label}:{side}:final_owned_source", all(
                identities.get(source["path"], {}).get("sha256") == source["sha256"] and
                identities.get(source["path"], {}).get("lf_sha256") == source["lf_sha256"]
                for source in sources
            ))

require("final_components_191_zero_fail", test_totals(CHECKS / "014-components-all") == {
    "targets": 42, "passed": 191, "failed": 0, "ignored": 0, "measured": 0, "filtered_out": 0})
require("final_apex_app_fresh_93_one_ignored", test_totals(CHECKS / "017-apex-app-all") == {
    "targets": 39, "passed": 93, "failed": 0, "ignored": 1, "measured": 0, "filtered_out": 0})
require("final_apex_app_after_components", records[-1]["started_utc"] >
        next(item["finished_utc"] for item in records if item["label"] == "014-components-all"))

initial = json.loads((HERE / "initial/apply-result.json").read_text(encoding="utf-8"))
require("initial_patch_identity", file_identity(HERE / "initial/before-apply-changes.patch")["sha256"] ==
        initial["applied_patch_sha256"])
require("initial_before_identity", file_identity(HERE / "initial/before-apply-proposal.json")["sha256"] ==
        initial["before_identity_sha256"])
require("candidate_to_final_patch_identity", file_identity(HERE / "candidate-to-final.patch")["sha256"] ==
        "05c8c7ae113a543c1a83e8aaa4c80170c2c7bdf751581989a7cd826b6bc49cb5")

command = ["git", "diff", "--check", "--", *[item["path"] for item in sources]]
result = subprocess.run(command, cwd=ROOT, capture_output=True)
(folder / "git-diff-check.stdout.log").write_bytes(result.stdout)
(folder / "git-diff-check.stderr.log").write_bytes(result.stderr)
(folder / "git-diff-check.exit.txt").write_text(f"{result.returncode}\n", encoding="ascii")
require("owned_source_git_diff_check", result.returncode == 0)

require("readme_lf", b"\r\n" not in (HERE / "README.md").read_bytes())
require("scripts_lf", all(b"\r\n" not in (HERE / name).read_bytes()
                          for name in ["run-check.py", "audit-evidence.py"]))
passed = all(item["passed"] for item in checks)
verification = {
    "stage": "Naive UI 2.45.3 Watermark text tiles",
    "date": "2026-12-11", "platform": "Windows", "started_utc": started,
    "finished_utc": datetime.now(timezone.utc).isoformat(), "evidence_integrity_passed": passed,
    "owned_source_manifest": "source-final.json", "source_reference": "reference/identity.json",
    "checks": checks, "executions": records,
    "final_windows_regression": {
        "components": test_totals(CHECKS / "014-components-all"),
        "apex_app": test_totals(CHECKS / "017-apex-app-all"),
        "strict_clippy_exit": 0, "format_check_exit": 0,
        "apex_app_scope": "fresh final eight-path source before subsequent Fluent binding six-path application",
        "apex_app_ignored": "nested_alias_link_resolution: existing local timing probe; no machine-independent threshold",
    },
    "evidence_boundaries": {
        "text_subset_implemented": True, "all_naive_watermark_features_complete": False,
        "frozen_source_call_replay": True, "call_replay_final_cargo_window_rerun": False,
        "actual_browser_pixel_comparison": False, "native_gpu_watermark_capture": False,
        "native_software_watermark_capture": False, "frame_rate_acceptance": False,
        "macos_tested": False, "linux_tested": False, "whole_project_full_parity": False,
        "three_consecutive_full_acceptance_passes": False,
    },
    "remaining": [
        "image props, cross, globalRotate, fullscreen, selectable, slots, zIndex, debug and anti-tamper behavior",
        "center/right textAlign and complete CSS font attributes/selection",
        "actual browser Canvas/CSS pixel comparison including fractional size/DPI and sampler differences",
        "native GPU/software six cases and independent Windows capture",
        "strict native frame-interval and physical display performance acceptance; macOS/Linux tests",
        "all nine framework and component/application ecosystem coverage",
    ],
}
(HERE / "verification.json").write_text(json.dumps(verification, ensure_ascii=False, indent=2) + "\n",
                                      encoding="utf-8")
summary = {"evidence_integrity_passed": passed, "assertions": len(checks),
           "failed": [item["name"] for item in checks if not item["passed"]],
           "production_source_mutated": False, "cargo_executed": False,
           "browser_or_native_UI_executed": False}
output = json.dumps(summary, ensure_ascii=False) + "\n"
(folder / "stdout.log").write_text(output, encoding="utf-8")
(folder / "stderr.log").write_bytes(b"")
(folder / "exit.txt").write_text("0\n" if passed else "1\n", encoding="ascii")
(folder / "result.json").write_text(json.dumps({"command": ["python", str(Path(__file__).relative_to(ROOT))],
    "cwd": str(ROOT), "started_utc": started, "finished_utc": verification["finished_utc"],
    "exit_code": 0 if passed else 1, **summary}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
artifacts = [{"path": path.relative_to(HERE).as_posix(), **file_identity(path)}
             for path in sorted(HERE.rglob("*")) if path.is_file() and
             path.name != "artifact-manifest.json"]
(HERE / "artifact-manifest.json").write_text(json.dumps(artifacts, ensure_ascii=False, indent=2) + "\n",
                                           encoding="utf-8")
print(output, end="")
raise SystemExit(0 if passed else 1)
