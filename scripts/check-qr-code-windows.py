"""Compare all visible client pixels with four frozen QR references, on both backends."""

from __future__ import annotations

import argparse
import csv
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import sys
import time

from PIL import Image, ImageChops, ImageGrab


ROOT = Path(__file__).resolve().parents[1]
REFERENCE = ROOT / "evidence/parity/qr-code"
CASES = ("url-M", "unicode-H", "empty-L", "alphanumeric-Q")
WIN = runpy.run_path(str(Path(__file__).with_name("check-native-view-windows.py")))
api, require = WIN["api"], WIN["require"]
from_point = api("WindowFromPoint", w.HWND, w.POINT)
dpi_context = api("SetThreadDpiAwarenessContext", w.HANDLE, w.HANDLE)
dwm_corner = c.WinDLL("dwmapi").DwmSetWindowAttribute
dwm_corner.restype = w.LONG
dwm_corner.argtypes = [w.HWND, w.DWORD, c.POINTER(w.DWORD), w.DWORD]


def identity(path: Path) -> dict:
    data = path.read_bytes()
    return {"path": path.relative_to(ROOT).as_posix(), "bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest()}


def references() -> dict:
    csv.field_size_limit(1024 * 1024)  # Full RGBA hex exceeds the default 128-KiB field limit.
    with (REFERENCE / "input.tsv").open(encoding="utf-8", newline="") as stream:
        inputs = {row["id"]: row for row in csv.DictReader(stream, delimiter="\t")}
    with (REFERENCE / "pixels.tsv").open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    require(len(rows) == 4 and {row["id"] for row in rows} == set(CASES), "four frozen references")
    result = {}
    for row in rows:
        source = inputs[row["id"]]
        require(source["kind"] == "text" and source["min_version"] == "1"
                and source["max_version"] == "40" and source["mask"] == "-1"
                and source["boost"] == "1", "reference must match the public auto text encoder")
        width = int(row["width"])
        rgba = bytes.fromhex(row["rgba_hex"])
        require(len(rgba) == width * width * 4 and set(rgba[3::4]) == {255}, "dense opaque reference")
        require(hashlib.sha256(rgba).hexdigest() == row["sha256"], "frozen reference SHA256")
        row["image"] = Image.frombytes("RGBA", (width, width), rgba).convert("RGB")
        row["module_count"] = width // int(row["module_px"]) - 2 * int(row["quiet_modules"])
        row["input"] = source
        result[row["id"]] = row
    return result


def expected_client(reference: Image.Image, size: tuple[int, int], dpi: int) -> Image.Image:
    """Unsnapped image content: exact rational pixel-center sampling at measured DPI."""
    width, height = size
    pixels = bytearray(b"\xff\xff\xff" * (width * height))
    source = reference.tobytes()
    side = reference.width
    # Image content keeps logical edges; only its border/query box is snapped.
    first = -(-(32 * dpi - 96) // 192)
    end = -(-(2 * (16 + side) * dpi - 96) // 192)
    require(0 <= first < end <= min(size), "complete QR and quiet zone must fit the client")
    samples = [((2 * pixel + 1) * 96 - 32 * dpi) // (2 * dpi) for pixel in range(first, end)]
    require(all(0 <= value < side for value in samples), "nearest sampling bounds")
    for y, sy in zip(range(first, end), samples):
        start = (y * width + first) * 3
        row = b"".join(source[(sy * side + sx) * 3:(sy * side + sx) * 3 + 3] for sx in samples)
        pixels[start:start + len(row)] = row
    return Image.frombytes("RGB", (width, height), bytes(pixels))


def difference(expected: Image.Image, actual: Image.Image) -> dict:
    require(expected.mode == actual.mode == "RGB" and expected.size == actual.size, "RGB extent")
    delta = ImageChops.difference(expected, actual)
    raw = delta.tobytes()
    return {"different_pixels": sum(bool(raw[i] or raw[i + 1] or raw[i + 2]) for i in range(0, len(raw), 3)),
            "max_channel_delta": max(raw, default=0), "difference_bounds": delta.getbbox(),
            "actual_rgb_sha256": hashlib.sha256(actual.tobytes()).hexdigest(),
            "expected_rgb_sha256": hashlib.sha256(expected.tobytes()).hexdigest()}


def self_test() -> None:
    require(__debug__, "run without -O; exact pixel verification must remain enabled")
    plain = Image.new("RGB", (3, 2), (255, 255, 255))
    changed = plain.copy()
    changed.putpixel((1, 1), (254, 255, 255))
    diff = difference(plain, changed)
    require(diff["different_pixels"] == 1 and diff["max_channel_delta"] == 1
            and diff["difference_bounds"] == (1, 1, 2, 2), "single-pixel falsification self-test")
    require(difference(plain, plain)["different_pixels"] == 0, "equal-pixel self-test")
    tiny = Image.new("RGB", (2, 2), (20, 40, 70))
    require(expected_client(tiny, (32, 32), 96).crop((16, 16, 18, 18)).tobytes() == tiny.tobytes(),
            "96-DPI mapping self-test")
    stripes = Image.new("RGB", (37, 37))
    for y in range(37):
        for x in range(37):
            stripes.putpixel((x, y), (x, x, x))
    mapped = expected_client(stripes, (100, 100), 144)
    require(mapped.getpixel((46, 46)) == (15, 15, 15)
            and mapped.getpixel((78, 78)) == (36, 36, 36)
            and mapped.getpixel((79, 78)) == (255, 255, 255),
            "144-DPI integer texel boundary and unsnapped half-pixel edge self-test")


def capture(exe: Path, folder: Path, backend: str, case: str, reference: dict) -> dict:
    folder.mkdir()
    result = {"case": case, "backend_requested": backend, "passed": False,
              "reference_rgba_sha256": reference["sha256"]}
    actual = expected = None
    hwnd = None
    problem = None
    attempts = 0
    occluded = 0
    with (folder / "stdout.txt").open("xb") as stdout, (folder / "stderr.txt").open("xb") as stderr:
        with subprocess.Popen([str(exe), f"--{backend}", case], cwd=ROOT,
                              stdin=subprocess.DEVNULL, stdout=stdout, stderr=stderr,
                              creationflags=subprocess.CREATE_NO_WINDOW) as app:
            result["pid"] = app.pid

            def owned(candidate) -> bool:
                pid = w.DWORD()
                return bool(candidate and WIN["is_window"](candidate)
                            and WIN["owner"](candidate, c.byref(pid)) and pid.value == app.pid)

            def wait(probe, reason):
                end = time.monotonic() + 15
                while time.monotonic() < end and app.poll() is None:
                    if value := probe():
                        return value
                    time.sleep(0.05)
                raise RuntimeError(f"{reason}; owned process exit={app.poll()}")

            try:
                title = f"Apex QRCode/{app.pid}/{case}"
                hwnd = wait(lambda: WIN["find"](None, title), "find exact QR window")
                wait(lambda: owned(hwnd) and WIN["visible"](hwnd),
                     "wait for owned window to become visible")
                result.update(title=title, hwnd=int(hwnd), visible_owned_window=True)
                require(WIN["resize"](hwnd, w.HWND(-1), 64, 64, 0, 0, 0x0211), "expose only owned window")
                corner = w.DWORD(1)  # DWMWCP_DONOTROUND, for a rectangular client capture.
                result["dwm_corner_preference_hresult"] = int(dwm_corner(hwnd, 33, c.byref(corner), c.sizeof(corner)))
                previous = None

                def observe():
                    nonlocal actual, expected, previous, attempts, occluded
                    require(owned(hwnd), "window ownership remained valid")
                    bounds, origin = w.RECT(), w.POINT()
                    require(WIN["client"](hwnd, c.byref(bounds)) and WIN["origin"](hwnd, c.byref(origin)),
                            "read physical client bounds")
                    size = (bounds.right, bounds.bottom)
                    dpi = WIN["get_dpi"](hwnd)
                    require(dpi > 0 and min(size) > 0, "physical DPI and client extent")
                    coordinates = [(x, y) for x in (1, size[0] - 2) for y in (1, size[1] - 2)]
                    side = int(reference["width"])
                    first = -(-(32 * dpi - 96) // 192)
                    end = -(-(2 * (16 + side) * dpi - 96) // 192)
                    coordinates += [(x, y) for x in (first, end - 1) for y in (first, end - 1)]
                    coordinates.append(((first + end) // 2, (first + end) // 2))
                    blocked = [(x, y, from_point(w.POINT(origin.x + x, origin.y + y)))
                               for x, y in coordinates]
                    blocked = [(x, y, int(other or 0)) for x, y, other in blocked if other != hwnd]
                    if blocked:
                        occluded += 1
                        result["last_occlusion"] = blocked
                        return None
                    attempts += 1
                    image = ImageGrab.grab((origin.x, origin.y, origin.x + size[0], origin.y + size[1]),
                                           all_screens=True).convert("RGB")
                    require(image.size == size, "physical screenshot extent")
                    if any(from_point(w.POINT(origin.x + x, origin.y + y)) != hwnd for x, y in coordinates):
                        occluded += 1
                        return None
                    expected = expected_client(reference["image"], size, dpi)
                    actual = image
                    rgb = image.tobytes()
                    same = previous == (size, dpi, rgb)
                    previous = (size, dpi, rgb)
                    diff = difference(expected, image)
                    result.update(diff, client_px=list(size), dpi=dpi, client_origin_px=[origin.x, origin.y],
                                  qr_pixel_center_bounds=[first, first, end, end],
                                  stable_consecutive_captures=2 if same else 1)
                    return image if same and diff["different_pixels"] == 0 else None

                wait(observe, "two stable full-client exact pixel captures")
                result["passed"] = True
            except Exception as error:
                problem = str(error)
            finally:
                if hwnd and app.poll() is None and owned(hwnd):
                    if not WIN["post"](hwnd, 0x0010, 0, 0):
                        problem = problem or "WM_CLOSE to owned QR window failed"
                try:
                    app.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    app.kill()  # Popen object identifies only the process launched above.
                    app.wait(timeout=5)
                    problem = problem or "owned QR process required forced termination"
                result["exit_code"] = app.returncode
    for name, image in (("actual.png", actual), ("expected.png", expected)):
        if image is not None:
            with (folder / name).open("xb") as stream:
                image.save(stream, format="PNG")
    try:
        rows = [json.loads(line) for line in (folder / "stdout.txt").read_text().splitlines()]
        geometries = [row for row in rows if row.get("kind") == "geometry"]
        closed = [row for row in rows if row.get("kind") == "closed"]
        require(geometries and len(closed) == 1, "native geometry and closing FrameStats present")
        last = geometries[-1]
        side = int(reference["width"])
        dpi = result["dpi"]
        left = ((16 * dpi + 48) // 96) * 96 / dpi
        right = (((16 + side) * dpi + 48) // 96) * 96 / dpi
        require(all(abs(actual - expected) < 1e-4 for actual, expected in
                    zip(last["bounds"], [left, left, right, right])) and last["role"] == "Image",
                "actual public QR image geometry and role")
        count = reference["module_count"]
        require(last["label"] == f"QR code, {count} by {count} modules", "native accessible image label")
        require(abs(last["scale"] - result["dpi"] / 96) < 1e-6, "native scale agrees with measured DPI")
        stats = closed[0]
        require(app.returncode == 0 and stats["frames"] > 0 and not stats["render_error"], "native clean close")
        require(stats["backend"] == f"--{backend}" and
                stats["gpu_submissions"] == (stats["frames"] if backend == "gpu" else 0),
                "FrameStats verifies every presented frame used requested backend")
        result["native_geometry"] = last
        result["native_frame_counters"] = stats
    except Exception as error:
        problem = problem or str(error)
    result.update(capture_attempts=attempts, occlusion_rejections=occluded,
                  passed=result["passed"] and problem is None)
    if problem:
        result["failure"] = problem
    result["artifacts"] = [identity(path) for path in sorted(folder.iterdir())]
    (folder / "result.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path, help="new absent directory; existing evidence is never overwritten")
    args = parser.parse_args()
    exe, output = args.exe.resolve(), args.output.resolve()
    require(exe.is_file() and output.is_relative_to(ROOT), "example exists and output stays in workspace")
    self_test()
    refs = references()
    output.mkdir(parents=True, exist_ok=False)
    previous_context = dpi_context(w.HANDLE(-4))
    require(previous_context, "physical per-monitor DPI coordinate context")
    results = []
    try:
        for backend in ("gpu", "software"):
            for case in CASES:
                row = capture(exe, output / f"{backend}-{case}", backend, case, refs[case])
                results.append(row)
                print(f"{backend} {case}: {'PASS' if row['passed'] else 'FAIL'}; "
                      f"different pixels={row.get('different_pixels')}; DPI={row.get('dpi')}", flush=True)
    finally:
        require(dpi_context(previous_context), "restore previous thread DPI context")
    sources = ["scripts/check-qr-code-windows.py", "scripts/check-native-view-windows.py",
               "crates/apex-runtime/examples/qr_code.rs", "crates/apex-runtime/src/view.rs",
               "crates/apex-runtime/src/presenter.rs", "crates/apex-software/src/raster.rs",
               "crates/apex-render/src/quads.wgsl", "evidence/parity/qr-code/input.tsv",
               "crates/apex-layout/src/tree.rs", "crates/apex-software/tests/image_nearest_fractional.rs",
               "crates/apex-components/src/paint.rs",
               "evidence/parity/qr-code/matrices.tsv", "evidence/parity/qr-code/pixels.tsv"]
    manifest = {"platform": str(sys.getwindowsversion()), "python": sys.version,
                "pillow": Image.__version__, "scope": "functional exact visible pixels; no FPS or decoder claim",
                "git_head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "executable": identity(exe), "source_files": [identity(ROOT / name) for name in sources],
                "reference_origin": "four frozen Nayuki/Naive 2.45.3 independent RGBA fixtures; public auto-text parameters checked",
                "dpi_mapping": "Image content remains unsnapped: exact rational pixel-center nearest at measured DPI and 16-DIP inset; border/query edges round(edge*DPI/96); white client background",
                "exact_pass_requires": "zero different pixels across full client; two identical captures; owned HWND; clean close; FrameStats backend",
                "passed": len(results) == 8 and all(row["passed"] for row in results), "cases": results}
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return 0 if manifest["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
