"""CLI-first real-browser capture of frozen Naive cases; no Apex comparison."""
import base64
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
WORKSPACE = ROOT.parents[2]
OUTPUT = WORKSPACE / "output/playwright/watermark-reference"
CLI = ["C:/nodejs/node.exe", "C:/nodejs/node_modules/npm/bin/npx-cli.js", "--prefix", str(ROOT),
       "--no-install", "playwright-cli"]
CASES = json.loads((ROOT / "cases.json").read_text(encoding="utf-8"))
FONT_CODE = """async (page) => {
 const c = await page.context().newCDPSession(page);
 await c.send('DOM.enable'); await c.send('CSS.enable');
 const d = await c.send('DOM.getDocument');
 const n = await c.send('DOM.querySelector', {nodeId:d.root.nodeId,selector:'#font-proof'});
 const fonts = await c.send('CSS.getPlatformFontsForNode', {nodeId:n.nodeId});
 const version = await c.send('Browser.getVersion');
 await c.detach(); return {fonts,version};
}"""
(ROOT / "fonts.cdp.js").write_text(FONT_CODE + "\n", encoding="utf-8")
counter = max(int(path.name.split("-", 1)[0]) for path in (ROOT / "checks").iterdir()
              if path.is_dir() and path.name.split("-", 1)[0].isdigit())
executions = []
captures = []
resume_dpi1 = sys.argv[1:] == ["--resume-dpi1"]
assert not sys.argv[1:] or resume_dpi1


def command(session, label, *args):
    global counter
    counter += 1
    full = [*CLI, f"-s={session}", *args]
    folder = ROOT / "checks" / f"{counter:03}-{label}"
    folder.mkdir(exist_ok=False)
    started = datetime.now(timezone.utc).isoformat()
    result = subprocess.run(full, cwd=OUTPUT, capture_output=True)
    (folder / "stdout.log").write_bytes(result.stdout)
    (folder / "stderr.log").write_bytes(result.stderr)
    (folder / "exit.txt").write_text(f"{result.returncode}\n", encoding="ascii")
    record = {"command": full, "cwd": str(OUTPUT), "started_utc": started,
              "finished_utc": datetime.now(timezone.utc).isoformat(), "exit_code": result.returncode}
    (folder / "result.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    executions.append({"check": folder.name, **record})
    if result.returncode:
        raise RuntimeError(f"{folder.name} failed: {result.returncode}")
    return result.stdout.decode("utf-8")


def snapshot(session, label):
    text = command(session, label, "snapshot")
    refs = dict(re.findall(r'button "([^"\n]+)"[^\n]*?\[ref=([^\]]+)\]', text))
    frame = re.search(r'generic "Reference frame" \[ref=([^\]]+)\]', text)
    assert frame and all(item["name"] in refs for item in CASES), text
    return refs, frame.group(1)


def identity(data):
    return {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


try:
    for scale in [1, 1.25, 1.5, 1.75, 2]:
        tag = str(scale).replace(".", "_")
        session = f"watermark{tag}"
        destination = OUTPUT / f"dpi-{scale}"
        destination.mkdir(exist_ok=scale == 1 and resume_dpi1)
        if scale == 1 and resume_dpi1:
            assert not list(destination.glob("*.tile.png"))
        else:
            command(session, f"open-dpi-{tag}", "open", "http://127.0.0.1:18763",
                    f"--config=config-dpi-{scale}.json")
        refs, frame = snapshot(session, f"snapshot-dpi-{tag}")
        if scale != 1 or not resume_dpi1:
            command(session, f"trace-start-dpi-{tag}", "tracing-start")
        fonts_text = command(session, f"platform-fonts-dpi-{tag}", "--raw", "run-code",
                             f"--filename={ROOT / 'fonts.cdp.js'}")
        fonts = json.loads(fonts_text)
        (destination / "platform-fonts.json").write_text(json.dumps(fonts, indent=2) + "\n", encoding="utf-8")
        for item in CASES:
            name = item["name"]
            command(session, f"select-{name}-dpi-{tag}", "click", refs[name])
            refs, frame = snapshot(session, f"snapshot-{name}-dpi-{tag}")
            text = command(session, f"capture-{name}-dpi-{tag}", "--raw", "eval",
                           "() => window.reference.capture()")
            capture = json.loads(text)
            assert capture["case"] == item and capture["deviceScale"] == scale, capture
            assert not capture["errors"], capture["errors"]
            tile = capture["tile"]
            png = base64.b64decode(tile["dataURL"].split(",", 1)[1], validate=True)
            rgba = base64.b64decode(tile["rgbaBase64"], validate=True)
            assert len(rgba) == tile["width"] * tile["height"] * 4 == tile["bytes"]
            assert png[:8] == b"\x89PNG\r\n\x1a\n"
            observed = sum(rgba[index] != 0 for index in range(3, len(rgba), 4))
            assert observed == tile["nonzeroAlpha"]
            assert (observed == 0) == (name in {"empty", "alpha0"})
            if name in {"empty", "alpha0"}:
                assert all(value == 0 for value in rgba)
            capture["artifact_identity"] = {"tile_png": identity(png), "tile_rgba": identity(rgba)}
            (destination / f"{name}.json").write_text(json.dumps(capture, indent=2) + "\n", encoding="utf-8")
            (destination / f"{name}.tile.png").write_bytes(png)
            (destination / f"{name}.tile.rgba").write_bytes(rgba)
            command(session, f"screenshot-{name}-dpi-{tag}", "screenshot", frame,
                    f"--filename=dpi-{scale}/{name}.frame.png", "--hires")
            screenshot = (destination / f"{name}.frame.png").read_bytes()
            captures.append({"scale": scale, "case": name, "changed": capture["changed"],
                             "tile": {k: tile[k] for k in ["width", "height", "bytes", "nonzeroAlpha", "maxAlpha"]},
                             "backgroundSize": capture["mounted"]["backgroundSize"],
                             "screenshot": identity(screenshot), "directory": destination.relative_to(OUTPUT).as_posix()})
            print(json.dumps(captures[-1]), flush=True)
        command(session, f"activate-under-dpi-{tag}", "click", refs["Activate background"])
        refs, frame = snapshot(session, f"snapshot-click-dpi-{tag}")
        click = json.loads(command(session, f"capture-click-dpi-{tag}", "--raw", "eval",
                                  "() => window.reference.capture()"))
        assert click["clicks"] == 1 and click["case"]["name"] == "alpha0"
        (destination / "activated-under.json").write_text(json.dumps(click, indent=2) + "\n", encoding="utf-8")
        command(session, f"console-dpi-{tag}", "console")
        command(session, f"requests-dpi-{tag}", "requests")
        command(session, f"trace-stop-dpi-{tag}", "tracing-stop")
        command(session, f"close-dpi-{tag}", "close")
finally:
    (ROOT / "capture-results.json").write_text(json.dumps({"captures": captures, "executions": executions,
        "authority": "actual frozen Naive component, browser Canvas/CSS, captured by Playwright CLI",
        "apex_equivalence_evaluated": False, "pixel_tolerance_used": False}, indent=2) + "\n", encoding="utf-8")

print(json.dumps({"complete": len(captures) == 30, "captured_cases": len(captures)}), flush=True)
