"""Measure first editable Rust page in the release Windows window; not a full-file Winc gate."""

from datetime import datetime
import hashlib
import os
from pathlib import Path
import platform
import runpy
import sys

ROOT = Path(__file__).resolve().parent.parent
editor = runpy.run_path(str(ROOT / "scripts/check-code-editor-windows.py"))
winc = runpy.run_path(str(ROOT / "scripts/measure-winc-windows.py"))
require, json_file = editor["require"], winc["json_file"]
HEADER = (b"/* Editing the opener recolors the next line.", b"let hidden = 77; */",
          b"fn main() {", b'    let name = "Apex";', b"    let frames = 165;", b"}")
BODY = b"const FRAMES: u32 = 165;"
RUNS = (((100, 1_000_000),), ((95, 36_000_000), (96, 5_000_000)))


def fixture(folder, runs):
    size = sum(width * count for width, count in runs)
    path = folder / f"rust-v1-{size}.rs"
    fresh = not path.exists()
    sha = hashlib.sha256()

    def line(value, width):
        return value.ljust(width - 1) + b"\n"

    with path.open("xb" if fresh else "rb") as file:
        def part(data):
            sha.update(data)
            if fresh:
                file.write(data)
            else:
                require(file.read(len(data)) == data, f"fixture bytes changed: {path}")

        for index, (width, count) in enumerate(runs):
            if index == 0:
                part(b"".join(line(row, width) for row in HEADER))
                count -= len(HEADER)
            blocks, tail = divmod(count, 32768)
            block = line(BODY, width) * 32768
            for _ in range(blocks):
                part(block)
            part(line(BODY, width) * tail)
    require(path.stat().st_size == size, f"unexpected fixture size: {path}")
    return path, {"bytes": size, "lines": sum(count for _, count in runs), "sha256": sha.hexdigest()}


def main():
    require(len(sys.argv) == 2, "usage: measure-large-code-editor-windows.py NEW_OUTPUT_DIR")
    folder = Path(sys.argv[1]).resolve()
    require(folder.is_relative_to(ROOT / "target/large-code-editor-windows"),
            "output must stay in target/large-code-editor-windows")
    folder.mkdir(parents=True, exist_ok=False)
    fixtures = folder.parent / "fixtures"
    fixtures.mkdir(exist_ok=True)
    exe = ROOT / "target/release/examples/code_editor.exe"
    sha = hashlib.sha256(exe.read_bytes()).hexdigest()
    w = editor["w"]
    dpi_aware = editor["api"]("SetProcessDpiAwarenessContext", w.BOOL, w.HANDLE)
    require(dpi_aware(w.HANDLE(-4)), "set capture DPI awareness")
    os.environ["WGPU_BACKEND"] = "dx12"
    os.environ.pop("APEX_LOG", None)
    report = {"captured_at": datetime.now().astimezone().isoformat(), "platform": platform.platform(),
              "executable_sha256": sha, "scope": "bounded disk page, not a continuous full-file editor",
              "cache": "fresh processes after fixture generation or verification; OS cache not flushed",
              "clock": "process launch to second matching visible window sample (25 ms polling); not scanout or input delay",
              "results": []}
    for runs in RUNS:
        source, identity = fixture(fixtures, runs)
        for label, backend in (("software", "--software"), ("dx12", "--gpu")):
            samples = []
            for repeat in range(1, winc["N"] + 1):
                name = f"{identity['bytes']}-{label}-{repeat}"
                dest = folder / name
                dest.mkdir()
                sample = editor["run"](exe, dest, backend, source, winc["memory"])
                json_file(dest / "receipt.json", sample)
                samples.append({"id": name, **sample})
                print(name, [round(row["launch_to_match_ms"], 2) for row in sample["observations"]],
                      flush=True)
            keys = ("launch_to_match_ms", "rss_bytes", "peak_rss_bytes")
            stages = {row["name"]: winc["stats"]([s["observations"][i] for s in samples], keys)
                      for i, row in enumerate(samples[0]["observations"])}
            report["results"].append({"fixture": identity, "backend": label, "stages": stages, "samples": samples})
    json_file(folder / "summary.json", report)


if __name__ == "__main__":
    main()
