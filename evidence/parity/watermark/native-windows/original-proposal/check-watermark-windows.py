"""Candidate: capture six public native Watermark cases at measured Windows DPI 144.

The default invocation does not run Cargo, browsers, npm or any build script.
Only the executable explicitly supplied by the caller is started. Pixel differences
are retained and cause a nonzero result; there is no epsilon, resizing or filtering.
"""

from __future__ import annotations

import argparse
import base64
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import sys
import time

from PIL import Image


ROOT = next(path for path in Path(__file__).resolve().parents
            if (path / "Cargo.toml").is_file() and (path / "crates").is_dir())
REFERENCE = ROOT / "evidence/parity/watermark/browser-reference-windows"
REFERENCE_MANIFEST_SHA256 = "a37eec1abec4e4d15678f934026d6de18ca1c8816a9f5afcd5697e44bd5a62ea"
CASES = ("default", "rotated", "fractional", "gap-ink", "empty", "alpha0")
SCALES = ("1", "1.25", "1.5", "1.75", "2")
SOURCE_PATHS = (
    "Cargo.toml", "Cargo.lock", "crates/apex-runtime/Cargo.toml",
    "crates/apex-runtime/examples/watermark.rs", "crates/apex-runtime/src/view.rs",
    "crates/apex-runtime/src/presenter.rs", "crates/apex-runtime/src/stats.rs",
    "crates/apex-components/src/widgets/watermark.rs",
    "crates/apex-components/src/widgets/watermark/tests.rs",
    "crates/apex-components/src/tree.rs", "crates/apex-components/src/paint.rs",
    "crates/apex-components/src/element.rs", "crates/apex-components/src/theme.rs",
    "crates/apex-components/src/tokens.rs", "crates/apex-scene/src/bitmap.rs",
    "crates/apex-scene/src/layer.rs", "crates/apex-scene/src/graph.rs",
    "crates/apex-core/src/color.rs", "crates/apex-text/src/shape.rs",
    "crates/apex-text/src/atlas.rs", "crates/apex-render/src/quads.wgsl",
    "crates/apex-render/src/quads.rs", "crates/apex-render/src/textures.rs",
    "crates/apex-software/src/raster.rs",
    "crates/apex-platform/src/window.rs", "crates/apex-layout/src/tree.rs",
    "scripts/check-native-view-windows.py",
)


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def identity(path: Path, root: Path = ROOT) -> dict:
    data = path.read_bytes()
    return {"path": path.relative_to(root).as_posix(), "bytes": len(data), "sha256": sha(data)}


def write_json(path: Path, value) -> None:
    with path.open("x", encoding="utf-8", newline="\n") as stream:
        stream.write(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def load_rows(path: Path) -> list:
    # A running producer can leave one unfinished final line. Preserve the original
    # log and use only complete JSON rows until the owned process has exited.
    rows = []
    for line in path.read_bytes().splitlines():
        try:
            rows.append(json.loads(line))
        except (ValueError, UnicodeDecodeError):
            pass
    return rows


def difference(expected: Image.Image, actual: Image.Image) -> dict:
    require(expected.mode == actual.mode and expected.size == actual.size,
            "compare the original equal extents and encodings; do not resize")
    channels = len(expected.getbands())
    eraw, araw = expected.tobytes(), actual.tobytes()
    count = max_delta = 0
    left, top, right, bottom = expected.width, expected.height, -1, -1
    channel_counts = [0] * channels
    for pixel, at in enumerate(range(0, len(eraw), channels)):
        changed = False
        for channel in range(channels):
            delta = abs(eraw[at + channel] - araw[at + channel])
            max_delta = max(max_delta, delta)
            if delta:
                changed = True
                channel_counts[channel] += 1
        if changed:
            count += 1
            x, y = pixel % expected.width, pixel // expected.width
            left, top, right, bottom = min(left, x), min(top, y), max(right, x), max(bottom, y)
    return {"mode": expected.mode, "pixels": list(expected.size), "different_pixels": count,
            "max_channel_delta": max_delta, "different_per_channel": channel_counts,
            "difference_bounds": [left, top, right + 1, bottom + 1] if count else None,
            "expected_sha256": sha(eraw), "actual_sha256": sha(araw), "exact": count == 0}


def periodic_cell(raw: bytes, atlas: tuple[int, int], cell: tuple[int, int]) -> tuple[bytes, dict]:
    """Crop only after verifying every atlas byte repeats at the reference cell extent.

    The component's private cell size is not exported. This independently checks
    periodicity at the real browser reference dimensions; it never labels a crop as
    an independently observed private Apex cell size.
    """
    aw, ah = atlas
    cw, ch = cell
    require(len(raw) == aw * ah * 4 and min(aw, ah, cw, ch) > 0, "dense actual RGBA atlas")
    require(aw % cw == 0 and ah % ch == 0, "actual atlas extent divisible by reference cell")
    row = aw * 4
    cropped = b"".join(raw[y * row:y * row + cw * 4] for y in range(ch))
    matched = True
    for y in range(ah):
        cell_row = cropped[(y % ch) * cw * 4:(y % ch + 1) * cw * 4]
        if raw[y * row:(y + 1) * row] != cell_row * (aw // cw):
            matched = False
    return cropped, {"reference_cell_px": list(cell), "actual_atlas_px": list(atlas),
                     "repeats": [aw // cw, ah // ch], "all_atlas_bytes_periodic": matched,
                     "method": "exact raw-byte periodicity at independent browser cell dimensions"}


def rgba_statistics(raw: bytes) -> dict:
    histogram = [0] * 256
    colors = set()
    for at in range(0, len(raw), 4):
        alpha = raw[at + 3]
        histogram[alpha] += 1
        if alpha:
            colors.add(tuple(raw[at:at + 3]))
    return {"nonzero_alpha": sum(histogram[1:]), "max_alpha": max(raw[3::4], default=0),
            "alpha_histogram": histogram, "distinct_nonzero_rgb": [list(color) for color in sorted(colors)]}


def references() -> tuple[dict, dict]:
    manifest_path = REFERENCE / "manifest.json"
    require(sha(manifest_path.read_bytes()) == REFERENCE_MANIFEST_SHA256, "frozen formal browser manifest bytes")
    manifest = json.loads(manifest_path.read_bytes())
    members = {row["path"]: row for row in manifest["artifacts"]}
    require(len(members) == manifest["artifact_count"] == 1178, "formal reference exact membership")
    selected = []

    def read(name: str) -> bytes:
        require(name in members, f"listed frozen reference: {name}")
        data = (REFERENCE / name).read_bytes()
        row = members[name]
        require(len(data) == row["bytes"] and sha(data) == row["sha256"], f"frozen reference bytes: {name}")
        selected.append({"path": name, "bytes": len(data), "sha256": sha(data)})
        return data

    read("original/source-identity.json")
    read("raw-target/index.html")
    read("raw-target/reference.js")
    read("raw-target/reference.css")
    authored = json.loads(read("raw-target/cases.json"))
    require([row["name"] for row in authored] == list(CASES), "six independent authored inputs")
    result = {}
    for scale in SCALES:
        read(f"raw-output/dpi-{scale}/platform-fonts.json")
        activated = json.loads(read(f"raw-output/dpi-{scale}/activated-under.json"))
        require(activated["case"]["name"] == "alpha0" and activated["clicks"] == 1,
                "actual browser underlying activation was recorded for alpha0")
        for item in authored:
            case = item["name"]
            prefix = f"raw-output/dpi-{scale}/{case}"
            record = json.loads(read(f"{prefix}.json"))
            png = read(f"{prefix}.tile.png")
            rgba = read(f"{prefix}.tile.rgba")
            frame = read(f"{prefix}.frame.png")
            require(record["case"] == item and record["deviceScale"] == float(scale), "actual reference input and DPI")
            require(record["package"] == "naive-ui@2.45.3 frozen dist/index.prod.js NWatermark + vue@3.5.34",
                    "actual frozen official Vue/Naive component authority")
            require(record["tile"]["dataURL"] == "data:image/png;base64," + base64.b64encode(png).decode(),
                    "tile PNG is the mounted official data URL")
            require(base64.b64decode(record["tile"]["rgbaBase64"]) == rgba,
                    "tile raw bytes are actual browser getImageData")
            px = (record["tile"]["width"], record["tile"]["height"])
            require(len(rgba) == px[0] * px[1] * 4 == record["tile"]["bytes"], "dense browser tile")
            require(sum(value != 0 for value in rgba[3::4]) == record["tile"]["nonzeroAlpha"], "actual browser alpha count")
            require(max(rgba[3::4]) == record["tile"]["maxAlpha"], "actual browser max alpha")
            result[(scale, case)] = {"record": record, "cell": px, "rgba": rgba,
                                     "tile_png_path": REFERENCE / f"{prefix}.tile.png",
                                     "frame_path": REFERENCE / f"{prefix}.frame.png",
                                     "frame_sha256": sha(frame)}
    lock = {"scope": "30 existing official browser references; no newly started browser",
            "manifest": identity(manifest_path, REFERENCE), "artifacts": selected,
            "cases": list(CASES), "browser_dpi_scales": list(SCALES),
            "native_dpi_scope": "only actual GetDpiForWindow=144 and Apex scale=1.5; never fake the other four scales"}
    return result, lock


def native_tile(folder: Path, row: dict, reference: dict, save: bool) -> dict:
    atlas = row["atlas"]
    ref = Image.frombytes("RGBA", reference["cell"], reference["rgba"])
    if atlas is None:
        require(not row["commands"], "no image commands when no actual atlas exists")
        return {"actual_image_present": False, "compared": False,
                "reference_all_bytes_zero": not any(reference["rgba"]),
                "expected_absence": row.get("case") in ("empty", "alpha0"),
                "boundary": "no synthetic native transparent tile is created or compared"}
    require(atlas["format"] == "Rgba8Srgb" and atlas["same_native_allocation"], "one actual straight-alpha atlas")
    raw_path = folder / "atlas" / atlas["file"]
    require(raw_path.parent == folder / "atlas" and raw_path.name == atlas["file"], "native export local basename")
    raw = raw_path.read_bytes()
    require(len(raw) == atlas["bytes"], "actual export byte length")
    px = tuple(atlas["pixels"])
    cell, period = periodic_cell(raw, px, reference["cell"])
    actual = Image.frombytes("RGBA", reference["cell"], cell)
    with Image.open(reference["tile_png_path"]) as png:
        decoded_png = png.convert("RGBA")
    require(decoded_png.size == reference["cell"], "independent PNG decoder extent")
    if save:
        with (folder / "actual-cell.rgba").open("xb") as stream:
            stream.write(cell)
        actual.save(folder / "actual-cell.png")
        decoded_png.save(folder / "reference-pillow-decoded-tile.png")
    result = {"actual_image_present": True, "compared": True, "actual_export": identity(raw_path),
              "periodicity": period, "browser_getImageData_rgba": difference(ref, actual),
              "pillow_decoded_original_png_rgba": difference(decoded_png, actual),
              "browser_getImageData_vs_pillow_png": difference(ref, decoded_png),
              "png_decode_tool": {"pillow": Image.__version__},
              "actual_cell_statistics": rgba_statistics(cell),
              "browser_cell_statistics": rgba_statistics(reference["rgba"]),
              "boundary": "actual Apex raw atlas crop versus actual browser decoded RGBA and separately the preserved PNG; no normalization"}
    nominal = reference["record"]["case"]["tile"][0] * reference["record"]["deviceScale"]
    width = reference["cell"][0]
    result["ink_right_of_nominal_tile_width"] = {
        "boundary_pixel_x": nominal,
        "actual_nonzero_alpha": sum(cell[at + 3] != 0 and (at // 4) % width >= nominal
                                     for at in range(0, len(cell), 4)),
        "browser_nonzero_alpha": sum(reference["rgba"][at + 3] != 0 and (at // 4) % width >= nominal
                                      for at in range(0, len(reference["rgba"]), 4)),
        "boundary": "gap is part of the actual repeating canvas and is allowed to contain text ink"}
    if row["commands"]:
        first = row["commands"][0]
        width = reference["record"]["case"]["tile"][0] + reference["record"]["case"]["gap"][0]
        ref_height = width * reference["cell"][1] / reference["cell"][0]
        l, t, r, b = first["destination"]
        repeats = period["repeats"]
        native = [(r - l) / repeats[0], (b - t) / repeats[1]]
        result["period_logical"] = {"native_from_actual_destination_and_verified_repeats": native,
                                    "reference_double_width_auto_height": [width, ref_height],
                                    "numbers_exactly_equal": native == [width, ref_height],
                                    "reference_css": reference["record"]["mounted"]["backgroundSize"],
                                    "boundary": "Apex public dimensions are f32; metadata numeric equality is reported separately from pixel equality"}
    return result


def validate_geometry(row: dict, case: str, dpi: int) -> None:
    require(row["scale"] == dpi / 96 == 1.5, "actual Apex scale must equal actual measured DPI 144")
    require(row["bounds"] == row["under_bounds"] == [0, 0, 320, 192], "actual whole-view logical geometry")
    require(row["role"] == "Some(Presentation)" and row["under_role"] == "Some(Button)", "actual dedicated presentation leaf and button")
    commands = row["commands"]
    require(len(commands) <= 400, "bounded actual retained image commands")
    if case in ("empty", "alpha0"):
        require(row["atlas"] is None and not commands, "empty/alpha0 actually draw no bitmap")
    else:
        atlas = row["atlas"]
        require(atlas and commands, "nonempty actual watermark atlas and commands")
        require(all(command["source"] == [0, 0, *atlas["pixels"]]
                    and command["clip"] == row["bounds"] and command["tint"] == [255, 255, 255, 255]
                    for command in commands), "all real source rectangles, full clip and unmodified tint")


def self_test() -> dict:
    require(__debug__, "run without -O; exact checks stay active")
    a = Image.new("RGBA", (3, 2), (0, 0, 0, 0))
    b = a.copy()
    b.putpixel((1, 1), (1, 0, 0, 0))
    d = difference(a, b)
    require(d["different_pixels"] == 1 and d["max_channel_delta"] == 1
            and d["difference_bounds"] == [1, 1, 2, 2], "transparent-RGB one-byte falsification")
    b.putpixel((1, 1), (0, 0, 0, 1))
    require(difference(a, b)["different_per_channel"] == [0, 0, 0, 1], "alpha-only falsification")
    require(difference(a, a)["exact"], "exact identical RGBA")
    cell = bytes(range(16))
    raw = (cell[:8] * 3 + cell[8:] * 3) * 2
    cropped, period = periodic_cell(raw, (6, 4), (2, 2))
    require(cropped == cell and period["all_atlas_bytes_periodic"], "independent exact crop and all repeats")
    changed = raw[:-1] + bytes([raw[-1] ^ 1])
    require(not periodic_cell(changed, (6, 4), (2, 2))[1]["all_atlas_bytes_periodic"], "last atlas byte falsification")
    try:
        periodic_cell(raw, (6, 4), (4, 2))
    except RuntimeError:
        pass
    else:
        raise RuntimeError("nondivisible crop must be rejected")
    return {"passed": True, "scope": "six pure comparator falsification checks; no native or browser execution"}


def capture(exe: Path, folder: Path, backend: str, case: str, reference: dict, win: dict) -> dict:
    from PIL import ImageGrab

    folder.mkdir()
    (folder / "atlas").mkdir()
    result = {"case": case, "backend_requested": backend, "capture_valid": False,
              "initial_full_frame_exact": False, "tile_browser_rgba_exact": False}
    actual = after = None
    initial_row = activated_row = None
    hwnd = None
    failures = []
    attempts = occluded = 0
    api = win["api"]
    from_point = api("WindowFromPoint", w.HWND, w.POINT)
    dwm = c.WinDLL("dwmapi").DwmSetWindowAttribute
    dwm.restype = w.LONG
    dwm.argtypes = [w.HWND, w.DWORD, c.POINTER(w.DWORD), w.DWORD]
    with Image.open(reference["frame_path"]) as source:
        require(source.size == (480, 288), "actual 1.5 browser frame is 480x288")
        expected = source.convert("RGB")
    with (folder / "stdout.txt").open("xb") as stdout, (folder / "stderr.txt").open("xb") as stderr:
        with subprocess.Popen([str(exe), f"--{backend}", case, str(folder / "atlas")], cwd=ROOT,
                              stdin=subprocess.DEVNULL, stdout=stdout, stderr=stderr,
                              creationflags=subprocess.CREATE_NO_WINDOW) as app:
            result["pid"] = app.pid

            def owned(candidate):
                pid = w.DWORD()
                return bool(candidate and win["is_window"](candidate)
                            and win["owner"](candidate, c.byref(pid)) and pid.value == app.pid)

            def wait(probe, reason):
                end = time.monotonic() + 15
                while time.monotonic() < end and app.poll() is None:
                    value = probe()
                    if value:
                        return value
                    time.sleep(0.05)
                raise RuntimeError(f"{reason}; owned process exit={app.poll()}")

            try:
                title = f"Apex Watermark/{app.pid}/{case}"
                hwnd = wait(lambda: win["find"](None, title), "exact native title")
                wait(lambda: owned(hwnd) and win["visible"](hwnd), "visible owned Watermark HWND")
                result.update(hwnd=int(hwnd), title=title, visible_owned_window=True)
                require(win["resize"](hwnd, w.HWND(-1), 64, 64, 0, 0, 0x0211), "expose only owned HWND; do not resize")
                corner = w.DWORD(1)
                result["dwm_corner_preference_hresult"] = int(dwm(hwnd, 33, c.byref(corner), c.sizeof(corner)))

                def stable(clicks: int):
                    previous = None

                    def observe():
                        nonlocal actual, after, initial_row, activated_row, previous, attempts, occluded
                        require(owned(hwnd), "capture ownership remains valid")
                        bounds, origin = w.RECT(), w.POINT()
                        require(win["client"](hwnd, c.byref(bounds)) and win["origin"](hwnd, c.byref(origin)), "actual physical client")
                        size = (bounds.right - bounds.left, bounds.bottom - bounds.top)
                        dpi = win["get_dpi"](hwnd)
                        result.update(dpi=dpi, client_px=list(size), client_origin_px=[origin.x, origin.y])
                        require(dpi == 144, "this candidate requires measured DPI 144; other scales are reference only")
                        require(size == (480, 288), "actual 320x192 logical client must be 480x288; never resize a mismatch to pass")
                        rows = [row for row in load_rows(folder / "stdout.txt")
                                if row.get("kind") == "presented-view" and row.get("clicks") == clicks]
                        if not rows:
                            return None
                        metadata = rows[-1]
                        validate_geometry(metadata, case, dpi)
                        coords = [(x, y) for x in (1, size[0] - 2) for y in (1, size[1] - 2)]
                        coords += [(size[0] // 2, size[1] // 2)]
                        blocked = [(x, y, int(from_point(w.POINT(origin.x + x, origin.y + y)) or 0))
                                   for x, y in coords if from_point(w.POINT(origin.x + x, origin.y + y)) != hwnd]
                        if blocked:
                            previous = None
                            occluded += 1
                            result["last_occlusion"] = blocked
                            return None
                        attempts += 1
                        image = ImageGrab.grab((origin.x, origin.y, origin.x + size[0], origin.y + size[1]),
                                               all_screens=True).convert("RGB")
                        require(image.size == size, "actual screenshot physical extent")
                        if any(from_point(w.POINT(origin.x + x, origin.y + y)) != hwnd for x, y in coords):
                            previous = None
                            occluded += 1
                            return None
                        state = (size, dpi, image.tobytes())
                        same = state == previous
                        previous = state
                        if clicks == 0:
                            actual, initial_row = image, metadata
                        else:
                            after, activated_row = image, metadata
                        result[f"stable_captures_clicks_{clicks}"] = 2 if same else 1
                        # Stability is independent of equality. Preserve a genuine
                        # mismatch promptly rather than waiting for a false match.
                        return image if same else None

                    return wait(observe, f"two identical owned captures at native clicks={clicks}")

                stable(0)
                point = 240 | (144 << 16)
                result["activation"] = {"method": "queued native WM_MOUSEMOVE/WM_LBUTTONDOWN/WM_LBUTTONUP to owned HWND",
                                        "client_px": [240, 144], "physical_mouse_claim": False}
                require(win["post"](hwnd, 0x0200, 0, point)
                        and win["post"](hwnd, 0x0201, 1, point)
                        and win["post"](hwnd, 0x0202, 0, point), "native queued underlying-button activation")
                stable(1)
                result["capture_valid"] = True
            except Exception as error:
                failures.append(str(error))
            finally:
                if hwnd and app.poll() is None and owned(hwnd):
                    if not win["post"](hwnd, 0x0010, 0, 0):
                        failures.append("WM_CLOSE to owned HWND failed")
                try:
                    app.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait(timeout=5)
                    failures.append("only the owned process required forced termination")
                result["exit_code"] = app.returncode
    for name, image in (("actual.frame.png", actual), ("activated.actual.frame.png", after)):
        if image is not None:
            image.save(folder / name)
    try:
        rows = load_rows(folder / "stdout.txt")
        closed = [row for row in rows if row.get("kind") == "closed"]
        require(len(closed) == 1 and app.returncode == 0, "one native clean-close row and exit zero")
        require(closed[0]["frames"] > 0 and not closed[0]["render_error"], "actual presented frame counters")
        require(closed[0]["backend"] == f"--{backend}"
                and closed[0]["gpu_submissions"] == (closed[0]["frames"] if backend == "gpu" else 0),
                "every presented frame used the requested native backend")
        result["native_frame_counters"] = closed[0]
        require(initial_row is not None and activated_row is not None and actual is not None and after is not None,
                "actual initial and activated captures and matching presented metadata")
        initial_row = dict(initial_row, case=case)
        result["initial_native_metadata"] = initial_row
        result["activated_native_metadata"] = activated_row
        result["full_frame"] = difference(expected, actual)
        result["initial_full_frame_exact"] = result["full_frame"]["exact"]
        result["tile"] = native_tile(folder, initial_row, reference, True)
        tile = result["tile"]
        if tile["actual_image_present"]:
            result["tile_browser_rgba_exact"] = (tile["periodicity"]["all_atlas_bytes_periodic"]
                                                   and tile["browser_getImageData_rgba"]["exact"])
        else:
            result["tile_browser_rgba_exact"] = tile["expected_absence"] and tile["reference_all_bytes_zero"]
        if case in ("empty", "alpha0"):
            derived = Image.new("RGB", (480, 288), (235, 245, 255))
            result["activated_flat_background"] = {
                "reference_kind": "harness-derived opaque RGB from frozen official browser button style; not a browser screenshot",
                "comparison": difference(derived, after)}
            require(result["activated_flat_background"]["comparison"]["exact"], "actual no-image activated full frame is the harness background")
    except Exception as error:
        failures.append(str(error))
    result.update(capture_attempts=attempts, occlusion_rejections=occluded, failures=failures,
                  capture_valid=result["capture_valid"] and not failures)
    result["all_comparison_checks_passed"] = (result["capture_valid"] and result["initial_full_frame_exact"]
                                               and result["tile_browser_rgba_exact"])
    result["artifacts"] = [identity(path, folder) for path in sorted(folder.rglob("*")) if path.is_file()]
    write_json(folder / "result.json", result)
    return result


def font_environment() -> dict:
    import winreg

    rows = []
    key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts"
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key) as handle:
        for index in range(winreg.QueryInfoKey(handle)[1]):
            name, value, kind = winreg.EnumValue(handle, index)
            if name.startswith("Arial "):
                path = Path(value)
                if not path.is_absolute():
                    path = Path("C:/Windows/Fonts") / path
                rows.append({"registry_name": name, "registry_filename": value, "registry_type": kind,
                             "file": {"path": str(path), "bytes": path.stat().st_size, "sha256": sha(path.read_bytes())}
                             if path.is_file() else None})
    previous = json.loads((REFERENCE / "original/source-identity.json").read_bytes())["fonts"]
    matched = []
    for prior in previous:
        present = next((row for row in rows if row["registry_name"] == prior["registry_name"]), None)
        original = prior["font_identity"]
        matched.append({"registry_name": prior["registry_name"],
                        "same_installed_bytes_as_browser_environment": bool(present and present["file"]
                            and present["file"]["bytes"] == original["bytes"]
                            and present["file"]["sha256"] == original["sha256"])})
    return {"installed_font_registry_and_files": rows,
            "browser_reference_installed_font_files": previous,
            "installed_environment_comparison": matched,
            "actual_apex_font_file_confirmed": False, "actual_canvas_font_file_confirmed": False,
            "boundary": "both request Arial; actual same font-file selection is not exposed by the existing public Ui or Canvas probe"}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path, help="new absent target/output directory")
    args = parser.parse_args()
    require(sys.platform == "win32", "actual Windows capture only")
    exe, output = args.exe.resolve(), args.output.resolve()
    require(exe.is_file() and output.is_relative_to(ROOT) and len(output.parts) > len(ROOT.parts)
            and output.parts[len(ROOT.parts)] in ("target", "output"), "explicit executable and new workspace scratch output")
    self_test()
    refs, lock = references()
    source_paths = [ROOT / name for name in SOURCE_PATHS]
    source_paths += [Path(__file__).resolve()]
    sources_before = [identity(path) for path in source_paths]
    exe_before = identity(exe)
    output.mkdir(parents=True, exist_ok=False)
    write_json(output / "reference-lock.json", lock)
    write_json(output / "sources-before.json", sources_before)
    write_json(output / "font-environment.json", font_environment())
    win = runpy.run_path(str(ROOT / "scripts/check-native-view-windows.py"))
    dpi_context = win["api"]("SetThreadDpiAwarenessContext", w.HANDLE, w.HANDLE)
    previous = dpi_context(w.HANDLE(-4))
    require(previous, "actual per-monitor physical coordinate context")
    results = []
    try:
        for backend in ("gpu", "software"):
            for case in CASES:
                row = capture(exe, output / f"{backend}-{case}", backend, case, refs[("1.5", case)], win)
                results.append(row)
                print(f"{backend} {case}: capture={row['capture_valid']} frame={row['initial_full_frame_exact']} "
                      f"tile={row['tile_browser_rgba_exact']} DPI={row.get('dpi')}", flush=True)
    finally:
        require(dpi_context(previous), "restore original thread DPI context")
    sources_after = [identity(path) for path in source_paths]
    write_json(output / "sources-after.json", sources_after)
    exe_after = identity(exe)
    manifest = {"schema": 1, "scope": "six real native cases on two native backends at actual DPI144; strict independent tile and full-client comparison",
                "platform": str(sys.getwindowsversion()), "python": sys.version, "pillow": Image.__version__,
                "git_head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "executable_before": exe_before, "executable_after": exe_after,
                "executable_changed": exe_before != exe_after, "source_changed": sources_before != sources_after,
                "sources_before": sources_before, "sources_after": sources_after, "reference_lock": identity(output / "reference-lock.json", output),
                "native_cases_valid": len(results) == 12 and all(row["capture_valid"] for row in results),
                "all_initial_full_frame_exact": all(row["initial_full_frame_exact"] for row in results),
                "all_tile_browser_rgba_comparisons_or_expected_absences_passed": all(row["tile_browser_rgba_exact"] for row in results),
                "all_comparison_checks_passed": len(results) == 12 and all(row["all_comparison_checks_passed"] for row in results),
                "boundary": "no FPS, physical refresh, other native DPIs, exact font-file match or complete Watermark feature claim; comparison differences remain exact failures",
                "cases": results}
    manifest["passed"] = (manifest["all_comparison_checks_passed"] and not manifest["source_changed"]
                          and not manifest["executable_changed"])
    manifest["artifacts"] = [identity(path, output) for path in sorted(output.rglob("*")) if path.is_file()]
    write_json(output / "manifest.json", manifest)
    return 0 if manifest["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
