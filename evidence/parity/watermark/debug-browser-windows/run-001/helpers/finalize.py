"""Verify new recorded browser output and freeze it without recapturing."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from PIL import Image

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / "run-001"
CHECKS = OUT / "final-checks-002"
CHECKS.mkdir(exist_ok=False)
cli = ["C:/nodejs/node.exe", "C:/nodejs/node_modules/npm/bin/npx-cli.js", "--prefix", str(ROOT / "target/reference/watermark-browser-reference-proposed"), "--no-install", "playwright-cli"]
for name, args in [("cli-version", ["--version"]), ("session-list", ["list", "--json"])]:
    run = subprocess.run([*cli, *args], cwd=OUT / "captures", capture_output=True, timeout=60)
    (CHECKS / (name + ".stdout.raw")).write_bytes(run.stdout)
    (CHECKS / (name + ".stderr.raw")).write_bytes(run.stderr)
    (CHECKS / (name + ".json")).write_text(json.dumps({"command": [*cli, *args], "exit_code": run.returncode}, indent=2) + "\n", encoding="utf-8")
    assert run.returncode == 0
    if name == "session-list":
        assert "apex-wm-debug-20261212" not in run.stdout.decode("utf-8"), "our session remains live"
network_command = ["netstat", "-ano", "-p", "TCP"]
network = subprocess.run(network_command, capture_output=True, timeout=20)
assert network.returncode == 0
matches = [line for line in network.stdout.splitlines() if len(line.split()) == 5 and line.split()[0] == b"TCP" and line.split()[1].rsplit(b":", 1)[-1] == b"18774"]
assert not any(line.split()[3] == b"LISTENING" for line in matches)
(CHECKS / "port-matches.raw").write_bytes(b"\n".join(matches) + (b"\n" if matches else b""))
(CHECKS / "port-confirmation.json").write_text(json.dumps({"command": network_command, "exit_code": network.returncode, "host": "127.0.0.1", "port": 18774, "matched_local_port_rows": len(matches), "listening_rows": 0, "tcp_listening_absent": True, "full_stdout_sha256": sha256(network.stdout).hexdigest(), "stderr_sha256": sha256(network.stderr).hexdigest()}, indent=2) + "\n", encoding="utf-8")
cleanup = json.loads((OUT / "cleanup.json").read_bytes())
server = json.loads((OUT / "server.stdout.raw").read_bytes())
assert cleanup["owned_popen_pid"] == server["pid"] and cleanup["poll_after_wait"] == cleanup["exit_code"] == 1
summary = json.loads((OUT / "capture-results.json").read_bytes())
assert summary["complete"] and len(summary["captures"]) == 8 and all(row["exit_code"] == 0 for row in summary["commands"])
rows = []
for row in summary["captures"]:
    name = row["case"]
    png, rgba = OUT / "captures" / (name + ".tile.png"), OUT / "captures" / (name + ".tile.rgba")
    actual = json.loads((OUT / "captures" / (name + ".json")).read_bytes())
    with Image.open(png) as image:
        assert image.size == (48, 48)
        stored = image.convert("RGBA").tobytes()
    assert stored == rgba.read_bytes()
    assert sha256(stored).hexdigest() == row["rgba_sha256"] and sha256(png.read_bytes()).hexdigest() == row["png_sha256"]
    assert sum(stored[i] != 0 for i in range(3, len(stored), 4)) == row["nonzero_alpha"]
    assert actual["case"]["debug"] is True and not actual["errors"] and actual["deviceScale"] == 1.5
    with Image.open(OUT / "captures" / (name + ".frame.png")) as image:
        assert image.size == (480, 288)
    rows.append({**row, "original_png_rgba_equal_browser_decoded_rgba": True, "frame_physical_pixels": [480, 288]})
observed = {row["case"]: row for row in rows}
assert observed["empty-zero"]["nonzero_alpha"] == 0
assert observed["empty-ninety"]["nonzero_alpha"] == observed["empty-negative-ninety"]["nonzero_alpha"] == 188
assert observed["empty-ninety"]["rgba_sha256"] == observed["empty-negative-ninety"]["rgba_sha256"] == observed["cross-empty-ninety"]["rgba_sha256"]
assert observed["empty-forty-five"]["nonzero_alpha"] == 122
assert observed["alpha-zero"]["rgba_sha256"] == observed["newline-zero"]["rgba_sha256"]
verification = {"actual_browser_cases": 8, "actual_cli_commands_successful": len(summary["commands"]), "official_assets_unmodified": True, "png_rgba_decode_exact_cases": 8, "owned_server_exited_and_tcp_listener_absent": True, "owned_browser_session_absent": True, "captures": rows, "apex_pixel_parity": "not_tested", "native_physical_fps_acceptance": "not_tested", "complete_goal_passes": "0/3"}
(OUT / "verification.json").write_text(json.dumps(verification, indent=2) + "\n", encoding="utf-8")
helpers = OUT / "helpers"
helpers.mkdir(exist_ok=False)
for name in ("prepare.py", "server.mjs", "capture.py", "finalize.py"):
    (helpers / name).write_bytes((HERE / name).read_bytes())
files = [{"path": path.relative_to(OUT).as_posix(), "bytes": len(path.read_bytes()), "sha256": sha256(path.read_bytes()).hexdigest()} for path in sorted(OUT.rglob("*")) if path.is_file()]
manifest = {"schema": 1, "reference_cutoff": "2026-12-11", "artifact_count": len(files), "files": files, "full_functionality_or_performance_acceptance": False}
raw = (json.dumps(manifest, indent=2) + "\n").encode()
(OUT / "artifact-manifest.json").write_bytes(raw)
(HERE / "run-001-manifest.sha256").write_text(sha256(raw).hexdigest() + "\n", encoding="ascii")
print(json.dumps({"actual_browser_cases": 8, "cli_commands": len(summary["commands"]), "artifact_count": len(files), "manifest_sha256": sha256(raw).hexdigest(), "whole_goal_passes": "0/3"}))
