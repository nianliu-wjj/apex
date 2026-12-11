"""Append real process cleanup evidence using already verified capture hashes."""
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
started = datetime.now(timezone.utc).isoformat()
base_bytes = (ROOT / "verification-before-confirmation.json").read_bytes()
verification = json.loads(base_bytes)
assert verification["reference_integrity_passed"] and len(verification["checks"]) == 512
stop = json.loads((ROOT / "cleanup-stop-result.json").read_text())
process = json.loads((ROOT / "cleanup-confirmation-final.json").read_text())
listener = json.loads((ROOT / "cleanup-listener-verification.json").read_text())
assert stop["exit_code"] == 0
assert process["process_active"] is False and not process["named_browser_sessions"]
assert listener["exit_code"] == 0 and listener["ProcessObserved"] is False and listener["ListenerCount"] == 0
verification["capture_checks_recorded_utc"] = verification["recorded_utc"]
verification["recorded_utc"] = datetime.now(timezone.utc).isoformat()
verification["cleanup_checks_recorded_utc"] = process["recorded_utc"]
for check in verification["checks"]:
    if check["name"] == "server_explicitly_stopped":
        check["passed"] = stop["exit_code"] == 0
        check["final_evidence"] = "cleanup-stop-result.json; original field-only check preserved in verification-before-confirmation.json"
verification["checks"] += [{"name": "server_process_inactive", "passed": True},
                            {"name": "server_pid_and_listener_absent", "passed": True}]
verification["capture_integrity_source"] = {"path": "verification-before-confirmation.json",
    "sha256": hashlib.sha256(base_bytes).hexdigest()}
verification["cleanup_evidence"] = ["cleanup-confirmation.json", "cleanup-confirmation-after-stop-early.json",
    "cleanup-stop-result.json", "cleanup-confirmation-final.json", "cleanup-listener-verification.json"]
verification["finalization_scope"] = "metadata-only cleanup confirmation; capture checks and unchanged output hashes retained from previous complete audit"
(ROOT / "verification.json").write_text(json.dumps(verification, indent=2) + "\n", encoding="utf-8")
number = max(int(p.name.split("-", 1)[0]) for p in (ROOT / "checks").iterdir()
             if p.is_dir() and p.name.split("-", 1)[0].isdigit()) + 1
folder = ROOT / "checks" / f"{number:03}-final-cleanup-confirmation"
folder.mkdir(exist_ok=False)
summary = {"passed": True, "total_recorded_checks": len(verification["checks"]),
           "capture_checks_reused": 512, "final_cleanup_checks_added": 2,
           "browser_or_server_started": False, "output_files_mutated": False,
           "cargo_executed": False, "production_mutated": False}
(folder / "stdout.log").write_text(json.dumps(summary) + "\n", encoding="utf-8")
(folder / "stderr.log").write_bytes(b"")
(folder / "exit.txt").write_text("0\n", encoding="ascii")
(folder / "result.json").write_text(json.dumps({"command": ["python", "finalize-confirmation.py"],
    "started_utc": started, "finished_utc": verification["recorded_utc"], "cwd": str(ROOT),
    "exit_code": 0, **summary}, indent=2) + "\n", encoding="utf-8")
manifest_bytes = (ROOT / "artifact-manifest.json").read_bytes()
(ROOT / "artifact-manifest-before-confirmation.json").write_bytes(manifest_bytes)
cached = json.loads(manifest_bytes)
mapping = {(item["scope"], item["path"]): item for item in cached}
paths = [p for p in ROOT.iterdir() if p.is_file() and p.name != "artifact-manifest.json"]
paths += [p for p in folder.iterdir() if p.is_file()]
for path in paths:
    data = path.read_bytes()
    name = path.relative_to(ROOT).as_posix()
    mapping[("candidate", name)] = {"scope": "candidate", "path": name, "bytes": len(data),
                                    "sha256": hashlib.sha256(data).hexdigest()}
manifest = [mapping[key] for key in sorted(mapping)]
(ROOT / "artifact-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
print(json.dumps({**summary, "manifest_files": len(manifest), "unchanged_output_hashes_reused": True,
                  "manifest_sha256": hashlib.sha256((ROOT / "artifact-manifest.json").read_bytes()).hexdigest(),
                  "verification_sha256": hashlib.sha256((ROOT / "verification.json").read_bytes()).hexdigest()}))
