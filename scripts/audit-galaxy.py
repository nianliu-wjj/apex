"""Verify the Galaxy catalog or capture a static sample from the verified ZIP."""
import argparse
from collections import Counter
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
import json
from pathlib import Path
import platform
import subprocess
from threading import Thread
from uuid import uuid4
from zipfile import ZipFile

COMMIT = "adbd2adde0a299a3956ea288fb444ec01891ca41"
ARCHIVE_SIZE = 4_458_371
ARCHIVE_SHA256 = "4fad5b896f0b03f59c54667b3b6cec2ee8a7481e4e4e0350c9674f41ab87a321"
EXPECTED = {
    "Buttons": 1231,
    "Cards": 726,
    "loaders": 718,
    "Toggle-switches": 260,
    "Inputs": 226,
    "Forms": 180,
    "Checkboxes": 171,
    "Patterns": 103,
    "Radio-buttons": 102,
    "Tooltips": 62,
    "Notifications": 23,
}
EVIDENCE = Path(__file__).resolve().parents[1] / "evidence/parity/galaxy"
CATALOG = EVIDENCE / "catalog.sha256"
STATES = ("default", "hover", "pressed", "focus", "space")
PATTERN_INPUTS = ("hover", "pointer-down", "click", "Tab", "Space", "Enter")
PATTERN_CASES = ("196x86-1", "212x124-1.25", "212x124-1.5", "188x48-1.5", "113x91-2", "87x18-2")


def open_verified_zip(archive_path):
    with archive_path.open("rb") as file:
        data = file.read(ARCHIVE_SIZE + 1)
    if len(data) != ARCHIVE_SIZE or sha256(data).hexdigest() != ARCHIVE_SHA256:
        raise ValueError(f"ZIP does not match Galaxy commit {COMMIT}")

    return ZipFile(BytesIO(data))


def build_catalog(archive):
    prefix = f"galaxy-{COMMIT}/"
    samples = {}
    counts = Counter()
    for entry in archive.infolist():
        if not entry.filename.endswith(".html"):
            continue
        path = entry.filename.removeprefix(prefix)
        category, _, name = path.partition("/")
        if category not in EXPECTED or "/" in name or path in samples:
            raise ValueError(f"Unexpected or duplicate sample: {entry.filename}")
        samples[path] = sha256(archive.read(entry)).hexdigest()
        counts[category] += 1
    if counts != EXPECTED:
        raise ValueError(f"Unexpected category counts: {dict(counts)}")
    return "".join(f"{samples[path]}  {path}\n" for path in sorted(samples)).encode("utf-8")


def capture_reference(source, sample, output, cli, size, kind):
    # shortcut: static HTML buttons and inert viewport fills; custom controls and timelines need probes.
    width, height = size
    route = f"/reference.html?size={width}x{height}"
    page = b'<!doctype html><meta charset="utf-8">\n'
    if kind == "button":
        page += source
        probes = {"button": "results", "platform-font": "fonts"}
        captures = STATES
    else:
        # A definite parent height is required for the original height:100% to resolve.
        page += b'<div style="position:fixed;inset:0">' + source + b'\n</div>'
        probes = {"pattern": "pattern"}
        captures = list(PATTERN_CASES)
    cli = cli.resolve(strict=True)
    output = output.resolve()
    output.mkdir(parents=True)  # Refuse existing directories so captures cannot be mixed.

    class ReferenceHandler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path != route:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'; "
                             "base-uri 'none'; form-action 'none'")
            self.send_header("Content-Length", str(len(page)))
            self.end_headers()
            self.wfile.write(page)

        def log_message(self, *_args):
            pass

    session = f"-s=galaxy-{uuid4().hex}"

    def playwright(*args):
        result = subprocess.run(["node", str(cli), *args], cwd=output, timeout=45,
                                capture_output=True, text=True, encoding="utf-8")
        if result.returncode:
            raise ValueError(f"Playwright {args[0]} failed: {result.stderr or result.stdout}")
        return result.stdout.strip()

    version = playwright("--version")
    with ThreadingHTTPServer(("127.0.0.1", 0), ReferenceHandler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            url = f"http://127.0.0.1:{server.server_port}{route}"
            playwright(session, "open", "--browser=chrome", "--idle-timeout=60000", url)
            for probe, result in probes.items():
                text = playwright(session, "run-code", "--filename",
                                  str(EVIDENCE / f"probe-{probe}.js"), "--raw")
                record = json.loads(text)
                if result == "results" and (record.get("viewport") != {"width": width, "height": height}
                                            or record.get("dpr") != 1
                                            or set(record.get("states", ())) != set(STATES)):
                    raise ValueError("Mismatched viewport, DPR or incomplete browser states")
                if result == "pattern":
                    cases = record["cases"]
                    if tuple(cases) != PATTERN_CASES:
                        raise ValueError("Incomplete browser pattern cases")
                    for case, outcome in cases.items():
                        if tuple(step["name"] for step in outcome["steps"]) != PATTERN_INPUTS:
                            raise ValueError(f"Incomplete browser input sequence: {case}")
                        captures.extend(f"{case}-{step['name']}" for step in outcome["steps"] if not step["unchanged"])
                (output / f"chrome-{result}.json").write_text(text + "\n", encoding="utf-8", newline="\n")
        finally:
            try:
                playwright(session, "close")
            finally:
                server.shutdown()
                thread.join()

    files = ([f"chrome-{state}.png" for state in captures]
             + [f"chrome-{result}.json" for result in probes.values()])
    manifest = {"commit": COMMIT, "sample": sample, "source_sha256": sha256(source).hexdigest(),
                "page_sha256": sha256(page).hexdigest(), "platform": platform.platform(), "playwright": version,
                "probes": {f"probe-{name}.js": sha256((EVIDENCE / f"probe-{name}.js").read_bytes()).hexdigest()
                           for name in probes},
                "artifacts": {name: sha256((output / name).read_bytes()).hexdigest() for name in files}}
    (output / "reference.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"Captured {sample} at {output}; not a parity result.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--capture-button", metavar="CATALOG_ID")
    modes.add_argument("--capture-pattern", metavar="CATALOG_ID")
    parser.add_argument("--output", type=Path, help="new directory for the capture")
    parser.add_argument("--playwright-cli", type=Path, help="path to the installed playwright-cli.js")
    parser.add_argument("--size", type=int, nargs=2, metavar=("WIDTH", "HEIGHT"),
                        help="button viewport (default: 196 86)")
    args = parser.parse_args()
    sample = args.capture_button or args.capture_pattern
    kind, category = ("button", "Buttons") if args.capture_button else ("pattern", "Patterns")
    if sample and (not args.output or not args.playwright_cli):
        parser.error("capturing requires --output and --playwright-cli")
    if args.size and not args.capture_button:
        parser.error("--size requires --capture-button; pattern viewports are fixed by the probe")
    size = args.size or (196, 86)
    if not all(1 <= part <= 4096 for part in size):
        parser.error("both viewport dimensions must be between 1 and 4096")
    try:
        with open_verified_zip(args.archive) as archive:
            expected = build_catalog(archive)
            if expected != CATALOG.read_bytes().replace(b"\r\n", b"\n"):
                raise ValueError(f"{CATALOG}: paths or source SHA-256 do not match the pinned ZIP")
            if sample:
                if not sample.startswith(f"{category}/") or not sample.endswith(".html"):
                    raise ValueError(f"--capture-{kind} requires a {category}/ catalog ID")
                try:
                    source = archive.read(f"galaxy-{COMMIT}/{sample}")
                except KeyError:
                    raise ValueError(f"Not in the frozen catalog: {sample}") from None
                capture_reference(source, sample, args.output, args.playwright_cli, size, kind)
                return
    except (ValueError, OSError, subprocess.TimeoutExpired) as error:
        parser.exit(1, f"{error}\n")
    print(f"{len(expected.splitlines())} sample IDs verified; this does not check their implementations.")


if __name__ == "__main__":
    main()
