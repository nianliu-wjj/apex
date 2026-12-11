"""Compare the pinned Chrome/Apex pattern pixels without masking any differences."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import runpy

from PIL import Image, ImageChops

PATTERNS = {
    "Patterns/ArnavK-09_selfish-moose-79.html": ("selfish-moose-79", 0),
    "Patterns/16alves02_tender-cougar-31.html": ("tender-cougar-31", 1),
    "Patterns/Juanes200122_foolish-swan-57.html": ("foolish-swan-57", 0),
}
# Keep the fractional-period discrepancy in the exact-pass result, not an exception to it.
DIAGNOSTIC_CASES = {"foolish-swan-57": {"212x124-1.25": 1}}
CASE_WINDOWS = ("212x124-1.5", "188x48-1.5")


def compare(expected, actual, label, diagnostic_limit=0):
    if expected.size != actual.size:
        raise ValueError(f"{label}: expected {expected.size}, got {actual.size}")
    diff = ImageChops.difference(expected, actual)
    bounds = diff.getbbox()
    maximum = max(high for _, high in diff.getextrema()) if bounds else 0
    if maximum > diagnostic_limit:
        raise ValueError(f"{label}: RGB channel delta {maximum} inside {bounds} exceeds {diagnostic_limit}")
    data = diff.tobytes() if bounds else b""
    return {
        "physical_px": actual.size,
        "different_pixels": sum(bool(r or g or b) for r, g, b in zip(data[::3], data[1::3], data[2::3])),
        "max_channel_code_delta": maximum,
        "rgb_sha256": sha256(actual.tobytes()).hexdigest(),
    }


def check_windows(exe, directory, chrome, backend, sample_id, diagnostic_limit, *, pixels_only):
    import ctypes as c
    from ctypes import wintypes as w
    import os
    import subprocess
    import time

    from PIL import ImageGrab

    probe = runpy.run_path(str(Path(__file__).with_name("check-galaxy-windows.py")))
    win = probe["win32"]
    api, require = probe["api"], probe["require"]
    dpi_aware = api("SetThreadDpiAwarenessContext", w.HANDLE, w.HANDLE)
    mode = dpi_aware(w.HANDLE(-4))
    require(mode, "could not use physical desktop coordinates")
    foreground = api("GetForegroundWindow", w.HWND)
    set_dwm = c.WinDLL("dwmapi").DwmSetWindowAttribute
    set_dwm.argtypes = [w.HWND, w.DWORD, c.POINTER(w.DWORD), w.DWORD]
    set_dwm.restype = w.LONG
    scan_code = api("MapVirtualKeyW", w.UINT, w.UINT, w.UINT)
    saved = None
    if not pixels_only:
        saved = w.POINT()
        require(probe["get_pos"](c.byref(saved)), "could not read desktop cursor")
    args = [str(exe), "--sample", sample_id] + (["--gpu"] if backend != "software" else [])
    env = {**os.environ, "WGPU_BACKEND": backend}
    try:
        with subprocess.Popen(args, env=env, stdin=subprocess.DEVNULL,
                              creationflags=subprocess.CREATE_NO_WINDOW) as proc:
            hwnd = None

            def owned(window):
                pid = w.DWORD()
                return window and win["owner"](window, c.byref(pid)) and pid.value == proc.pid

            def wait(test, label):
                end = time.monotonic() + 10
                while time.monotonic() < end and proc.poll() is None:
                    if result := test():
                        return result
                    time.sleep(0.025)
                raise RuntimeError(f"{backend} did not reach {label}; child exit={proc.poll()}")

            def capture(size):
                inner, at = w.RECT(), w.POINT()
                if not (owned(hwnd) and win["client"](hwnd, c.byref(inner))
                        and win["origin"](hwnd, c.byref(at)) and (inner.right, inner.bottom) == size):
                    return None
                x, y = at.x, at.y
                width, height = size
                if any(probe["from_point"](w.POINT(px, py)) != hwnd
                       for px in (x, x + width - 1) for py in (y, y + height - 1)):
                    return None
                return ImageGrab.grab(bbox=(x, y, x + width, y + height), all_screens=True).convert("RGB")

            def send(msg, param, flags):
                require(owned(hwnd) and win["post"](hwnd, msg, param, flags), "post input to owned window")
                time.sleep(0.08)

            name = f"Galaxy \u00b7 {sample_id}"
            try:
                hwnd = wait(lambda: (handle if owned(handle := win["find"](None, name))
                                      and win["visible"](handle) else None), "visible window")
                require(win["get_dpi"](hwnd) == 144, "this desktop probe requires 150% scaling (144 DPI)")
                # Exclude native window chrome from the full client image; no pixel masking.
                for attribute, value in [(33, 1), (34, 0xFFFFFFFE)]:  # DONOTROUND, COLOR_NONE
                    config = w.DWORD(value)
                    status = set_dwm(hwnd, attribute, c.byref(config), c.sizeof(config))
                    require(status == 0, f"set DWM attribute {attribute}: {status & 0xFFFFFFFF:#x}")
                cases = {}
                for idx, case in enumerate(CASE_WINDOWS):
                    expected = chrome[case]
                    width, height = expected.size
                    if idx:
                        outer, inner = w.RECT(), w.RECT()
                        require(owned(hwnd) and win["rect"](hwnd, c.byref(outer))
                                and win["client"](hwnd, c.byref(inner)), "window extents before resize")
                        require(win["resize"](hwnd, None, 0, 0, width + outer.right - outer.left - inner.right,
                                              height + outer.bottom - outer.top - inner.bottom, 0x16), "resize")
                    wait(lambda: capture(expected.size), f"unoccluded {case}")
                    time.sleep(1.0)  # Let DWM present the newly resized client before comparison.
                    actual = wait(lambda: capture(expected.size), f"settled {case}")
                    path = directory / f"windows-{backend}-{case}.png"
                    with path.open("xb") as image:
                        actual.save(image, format="PNG")
                    cases[case] = compare(expected, actual, f"{backend} {case}", diagnostic_limit)
                    cases[case]["png_sha256"] = sha256(path.read_bytes()).hexdigest()
                inputs = []
                if not pixels_only:
                    wait(lambda: foreground() == hwnd, "owned foreground window")
                    baseline = actual  # Input must leave the last native client image exactly unchanged.
                    x, y = (part // 2 for part in baseline.size)
                    at = w.POINT(x, y)
                    require(owned(hwnd) and win["origin"](hwnd, c.byref(at)) and probe["from_point"](at) == hwnd
                            and probe["set_pos"](at.x, at.y), "move pointer inside owned window")
                    arrow = probe["load"](None, 32512)

                    def default_cursor():
                        info = probe["CursorInfo"](c.sizeof(probe["CursorInfo"]))
                        return (probe["cursor_info"](c.byref(info)) and info.flags & 1 and info.handle == arrow
                                and (info.screen.x, info.screen.y) == (at.x, at.y))

                    wait(default_cursor, "default arrow on pattern")
                    inputs.append("hover")
                    compare(baseline, wait(lambda: capture(baseline.size), "hover capture"), "hover")
                    coord = (y << 16) | x
                    for label, msg, param, flags in [("pointer-down", 0x0201, 1, coord), ("click", 0x0202, 0, coord)]:
                        send(msg, param, flags)
                        compare(baseline, wait(lambda: capture(baseline.size), label), label)
                        inputs.append(label)
                    for key, vk in [("Tab", 9), ("Space", 32), ("Enter", 13)]:
                        flags = 1 | (scan_code(vk, 0) << 16)
                        send(0x0100, vk, flags)
                        compare(baseline, wait(lambda: capture(baseline.size), f"{key} down"), f"{key} down")
                        send(0x0101, vk, flags | (3 << 30))
                        compare(baseline, wait(lambda: capture(baseline.size), f"{key} up"), f"{key} up")
                        inputs.append(key)
            finally:
                if proc.poll() is None and owned(hwnd):
                    win["post"](hwnd, 0x0010, 0, 0)
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)
            require(proc.returncode == 0, f"close pattern window: {proc.returncode}")
    finally:
        if saved is not None:
            probe["set_pos"](saved.x, saved.y)
        dpi_aware(mode)
    return {"dpi": 144, "cases": cases, "input_probe": "skipped" if pixels_only else "observed",
            "cursor": None if pixels_only else "arrow", "inputs_without_visual_change": inputs}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--windows", type=Path, help="also capture native software, DX12 and Vulkan using this example EXE")
    parser.add_argument("--pixels-only", action="store_true", help="skip native cursor/keyboard checks, recording only client pixels")
    args = parser.parse_args()
    if args.pixels_only and not args.windows:
        parser.error("--pixels-only requires --windows")
    directory = args.directory
    audit = runpy.run_path(str(Path(__file__).with_name("audit-galaxy.py")))
    manifest = json.loads((directory / "reference.json").read_bytes())
    catalog = dict(line.split("  ", 1)[::-1] for line in audit["CATALOG"].read_text(encoding="utf-8").splitlines())
    sample = manifest["sample"]
    if (sample not in PATTERNS or manifest["commit"] != audit["COMMIT"]
            or manifest["source_sha256"] != catalog.get(sample)):
        raise ValueError("capture does not identify a pinned native pattern")
    sample_id, diagnostic_limit = PATTERNS[sample]

    def checked(file):
        data = (directory / file).read_bytes()
        if sha256(data).hexdigest() != manifest["artifacts"][file]:
            raise ValueError(f"reference artifact changed: {file}")
        return data

    record = json.loads(checked("chrome-pattern.json"))
    chrome = {}
    chrome_steps, offscreen = {}, {}
    results = {
        "sample": sample,
        "browser": record["browser"],
        "diagnostic_max_channel_code_delta": diagnostic_limit,
        "browser_changed_pngs": chrome_steps,
        "offscreen_software": offscreen,
    }
    diagnostic_cases = DIAGNOSTIC_CASES.get(sample_id, {})
    if diagnostic_cases:
        results["offscreen_diagnostic_overrides"] = diagnostic_cases
    for case in audit["PATTERN_CASES"]:
        limit = diagnostic_cases.get(case, diagnostic_limit)
        with Image.open(BytesIO(checked(f"chrome-{case}.png"))) as image:
            chrome[case] = image.convert("RGB")
        steps = record["cases"][case]["steps"]
        if (tuple(step["name"] for step in steps) != audit["PATTERN_INPUTS"]
                or any(step["focus"] != "BODY" for step in steps)):
            raise ValueError(f"unexpected browser input receipt: {case}")
        for step in steps:
            if not step["unchanged"]:
                label = f"{case}-{step['name']}"
                with Image.open(BytesIO(checked(f"chrome-{label}.png"))) as image:
                    chrome_steps[label] = compare(chrome[case], image.convert("RGB"), label, limit)
        with Image.open(directory / f"apex-{case}.ppm") as image:
            offscreen[case] = compare(chrome[case], image.convert("RGB"), case, limit)
    compared = [*chrome_steps.values(), *offscreen.values()]
    if args.windows:
        exe = args.windows.resolve(strict=True)
        results["executable_sha256"] = sha256(exe.read_bytes()).hexdigest()
        native = {backend: check_windows(exe, directory, chrome, backend, sample_id, diagnostic_limit,
                                         pixels_only=args.pixels_only)
                  for backend in ("software", "dx12", "vulkan")}
        compared.extend(case for backend in native.values() for case in backend["cases"].values())
        results["native_windows"] = native
    results["all_compared_rgb_exact"] = all(case["different_pixels"] == 0 for case in compared)
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
