"""Capture four current owned files and their LF identities; no production writes."""
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REFERENCE = ROOT / "target/reference/runtime-window-ids-proposed"
proposal = json.loads((REFERENCE / "proposal.json").read_bytes())
paths = [row["path"] for row in proposal["production_paths"]]
before = {name: (ROOT / name).read_bytes() for name in paths}
source = json.loads((ROOT / "target/reference/windows-2026-12-12-window-ids/source.json").read_bytes())
command = ["git", "-c", "core.fsmonitor=false", "-C", str(ROOT), "rev-parse", "HEAD"]
result = subprocess.run(command, capture_output=True, check=False)
assert result.returncode == 0
after = {name: (ROOT / name).read_bytes() for name in paths}
assert before == after, "owned source changed during capture"
rows = []
for row in proposal["production_paths"]:
    name, raw = row["path"], before[row["path"]]
    lf = raw.replace(b"\r\n", b"\n")
    candidate = (REFERENCE / "candidate" / name).read_bytes().replace(b"\r\n", b"\n")
    assert lf == candidate and sha256(lf).hexdigest() == row["sha256"], "production deviates from original LF proposal"
    assert sha256(raw).hexdigest() == source[name], "owned raw source differs from frozen 676 snapshot"
    for directory, content in (("owned-source", raw), ("owned-lf", lf)):
        target = HERE / directory / name
        target.parent.mkdir(parents=True, exist_ok=True)
        if target.exists():
            assert target.read_bytes() == content
        else:
            target.write_bytes(content)
    rows.append({"path": name, "bytes": len(raw), "raw_sha256": sha256(raw).hexdigest(),
                 "lf_bytes": len(lf), "lf_sha256": sha256(lf).hexdigest(),
                 "matches_original_candidate_after_lf_normalization": True,
                 "matches_frozen_source_676": True, "base": row["base"]})
identity = {"observed_at_utc": datetime.now(timezone.utc).isoformat(),
    "head": result.stdout.decode().strip(), "head_command": command, "head_exit_code": result.returncode,
    "head_stdout_raw": result.stdout.decode(), "head_stderr_raw": result.stderr.decode(),
    "owned_paths": rows, "owned_source_before_after_identical": True, "whole_worktree_identity": False,
    "snapshot_contract": "four paths captured from current possibly dirty source; raw SHA matches frozen 676, LF matches original candidate; no full-goal acceptance"}
path = HERE / "owned-source-identity.json"
assert not path.exists()
path.write_text(json.dumps(identity, indent=2) + "\n", encoding="utf-8", newline="\n")
print(json.dumps({"owned_paths": len(paths), "before_after_identical": True,
                  "matches_original_lf_candidate_and_frozen_676": True, "head": identity["head"]}))
