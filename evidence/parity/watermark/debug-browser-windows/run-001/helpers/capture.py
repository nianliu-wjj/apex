"""CLI-first capture: no official algorithm modification and no Apex comparison."""
import base64
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import time
import urllib.request

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / "run-001"
CAPTURE = OUT / "captures"
CAPTURE.mkdir(exist_ok=False)
CHECKS = OUT / "checks"
CHECKS.mkdir(exist_ok=False)
SESSION = "apex-wm-debug-20261212"
CLI = ["C:/nodejs/node.exe", "C:/nodejs/node_modules/npm/bin/npx-cli.js", "--prefix", str(ROOT / "target/reference/watermark-browser-reference-proposed"), "--no-install", "playwright-cli", "-s=" + SESSION]
cases = json.loads((OUT / "cases.json").read_bytes())
records, captures = [], []

def command(label, *args):
    folder = CHECKS / (f"{len(records) + 1:03}-" + label)
    folder.mkdir(exist_ok=False)
    full = [*CLI, *args]
    started = datetime.now(timezone.utc).isoformat()
    run = subprocess.run(full, cwd=CAPTURE, capture_output=True, timeout=90)
    (folder / "stdout.raw").write_bytes(run.stdout)
    (folder / "stderr.raw").write_bytes(run.stderr)
    record = {"command": full, "cwd": str(CAPTURE), "started_utc": started, "finished_utc": datetime.now(timezone.utc).isoformat(), "exit_code": run.returncode, "stdout_sha256": sha256(run.stdout).hexdigest(), "stderr_sha256": sha256(run.stderr).hexdigest()}
    (folder / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    records.append(record)
    assert run.returncode == 0, run.stderr.decode("utf-8", errors="replace")
    return run.stdout.decode("utf-8")

def snapshot(label):
    text = command(label, "snapshot")
    refs = dict(re.findall(r'button "([^"\n]+)"[^\n]*?\[ref=([^\]]+)\]', text))
    frame = re.search(r'generic "Reference frame" \[ref=([^\]]+)\]', text)
    assert frame and all(case["name"] in refs for case in cases), text
    return refs, frame.group(1)

server_stdout = (OUT / "server.stdout.raw").open("xb")
server_stderr = (OUT / "server.stderr.raw").open("xb")
server_command = ["C:/nodejs/node.exe", str(HERE / "server.mjs"), str(OUT), "18774"]
server = subprocess.Popen(server_command, cwd=ROOT, stdout=server_stdout, stderr=server_stderr)
opened = False
try:
    for _ in range(100):
        assert server.poll() is None, "owned server exited before readiness"
        try:
            with urllib.request.urlopen("http://127.0.0.1:18774/", timeout=1) as response:
                assert response.status == 200
            break
        except OSError:
            time.sleep(0.05)
    else:
        raise RuntimeError("owned server did not become ready")
    command("open", "open", "http://127.0.0.1:18774", "--config=" + str(OUT / "config.json"))
    opened = True
    refs, frame = snapshot("initial-snapshot")
    command("trace-start", "tracing-start")
    for case in cases:
        name = case["name"]
        command("select-" + name, "click", refs[name])
        refs, frame = snapshot("snapshot-" + name)
        actual = json.loads(command("capture-" + name, "--raw", "eval", "() => window.reference.capture()"))
        assert actual["case"] == case and actual["deviceScale"] == 1.5 and not actual["errors"]
        tile = actual["tile"]
        png = base64.b64decode(tile["dataURL"].split(",", 1)[1], validate=True)
        rgba = base64.b64decode(tile["rgbaBase64"], validate=True)
        assert len(rgba) == tile["width"] * tile["height"] * 4 == tile["bytes"]
        nonzero = sum(rgba[i] != 0 for i in range(3, len(rgba), 4))
        assert tile["nonzeroAlpha"] == nonzero
        (CAPTURE / (name + ".json")).write_text(json.dumps(actual, indent=2) + "\n", encoding="utf-8")
        (CAPTURE / (name + ".tile.png")).write_bytes(png)
        (CAPTURE / (name + ".tile.rgba")).write_bytes(rgba)
        command("screenshot-" + name, "screenshot", frame, "--filename=" + name + ".frame.png", "--hires")
        observed = {"case": name, "tile_size": [tile["width"], tile["height"]], "nonzero_alpha": nonzero, "max_alpha": tile["maxAlpha"], "background_size": actual["mounted"]["backgroundSize"], "background_position": actual["mounted"]["backgroundPosition"], "png_sha256": sha256(png).hexdigest(), "rgba_sha256": sha256(rgba).hexdigest()}
        captures.append(observed)
        print(json.dumps(observed), flush=True)
    command("trace-stop", "tracing-stop")
finally:
    if opened:
        try:
            command("close", "close")
        except Exception as error:
            (OUT / "close-failure.txt").write_text(repr(error), encoding="utf-8")
    if server.poll() is None:
        server.terminate()
    exit_code = server.wait(timeout=20)
    server_stdout.close()
    server_stderr.close()
    cleanup = {"command": server_command, "owned_popen_pid": server.pid, "exit_code": exit_code, "poll_after_wait": server.poll(), "terminated_owned_child_only": True}
    (OUT / "cleanup.json").write_text(json.dumps(cleanup, indent=2) + "\n", encoding="utf-8")
    (OUT / "capture-results.json").write_text(json.dumps({"captures": captures, "commands": records, "complete": len(captures) == len(cases), "official_assets_unmodified": True, "apex_pixel_parity_tested": False, "native_physical_fps_acceptance": False}, indent=2) + "\n", encoding="utf-8")
assert len(captures) == len(cases)
print(json.dumps({"actual_browser_cases": len(captures), "complete": True}), flush=True)
