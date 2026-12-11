"""Require exact Chrome/Apex pixels for the selfish-moose-79 pattern."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import runpy

from PIL import Image, ImageChops

SAMPLE = "Patterns/ArnavK-09_selfish-moose-79.html"
CASE_WINDOWS = ("212x124-1.5", "188x48-1.5")


def compare(expected, actual, label):
    if expected.size != actual.size:
        raise ValueError(f"{label}: expected {expected.size}, got {actual.size}")
    diff = ImageChops.difference(expected, actual).getbbox()
    if diff is not None:
        raise ValueError(f"{label}: different RGB pixels inside {diff}")
    return {"physical_px": actual.size, "different_pixels": 0, "rgb_sha256": sha256(actual.tobytes()).hexdigest()}


def check_windows(exe, directory, chrome, backend):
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
    saved = w.POINT()
    require(probe["get_pos"](c.byref(saved)), "could not read desktop cursor")
    args = [str(exe)] + (["--gpu"] if backend != "software" else [])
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

            name = "Galaxy \u00b7 selfish-moose-79"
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
                    cases[case] = compare(expected, actual, f"{backend} {case}")
                    cases[case]["png_sha256"] = sha256(path.read_bytes()).hexdigest()
                wait(lambda: foreground() == hwnd, "owned foreground window")
                expected = chrome[CASE_WINDOWS[-1]]
                x, y = (part // 2 for part in expected.size)
                at = w.POINT(x, y)
                require(owned(hwnd) and win["origin"](hwnd, c.byref(at)) and probe["from_point"](at) == hwnd
                        and probe["set_pos"](at.x, at.y), "move pointer inside owned window")
                arrow = probe["load"](None, 32512)

                def default_cursor():
                    info = probe["CursorInfo"](c.sizeof(probe["CursorInfo"]))
                    return (probe["cursor_info"](c.byref(info)) and info.flags & 1 and info.handle == arrow
                            and (info.screen.x, info.screen.y) == (at.x, at.y))

                wait(default_cursor, "default arrow on pattern")
                inputs = ["hover"]
                compare(expected, wait(lambda: capture(expected.size), "hover capture"), "hover")
                coord = (y << 16) | x
                for label, msg, param, flags in [("pointer-down", 0x0201, 1, coord), ("click", 0x0202, 0, coord)]:
                    send(msg, param, flags)
                    compare(expected, wait(lambda: capture(expected.size), label), label)
                    inputs.append(label)
                for key, vk in [("Tab", 9), ("Space", 32), ("Enter", 13)]:
                    flags = 1 | (scan_code(vk, 0) << 16)
                    send(0x0100, vk, flags)
                    compare(expected, wait(lambda: capture(expected.size), f"{key} down"), f"{key} down")
                    send(0x0101, vk, flags | (3 << 30))
                    compare(expected, wait(lambda: capture(expected.size), f"{key} up"), f"{key} up")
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
        probe["set_pos"](saved.x, saved.y)
        dpi_aware(mode)
    return {"dpi": 144, "cases": cases, "cursor": "arrow", "inputs_without_visual_change": inputs}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--windows", type=Path, help="also capture native software, DX12 and Vulkan using this example EXE")
    args = parser.parse_args()
    directory = args.directory
    audit = runpy.run_path(str(Path(__file__).with_name("audit-galaxy.py")))
    manifest = json.loads((directory / "reference.json").read_bytes())
    catalog = dict(line.split("  ", 1)[::-1] for line in audit["CATALOG"].read_text(encoding="utf-8").splitlines())
    if (manifest["commit"], manifest["sample"], manifest["source_sha256"]) != (audit["COMMIT"], SAMPLE, catalog[SAMPLE]):
        raise ValueError("capture does not identify the pinned pattern")

    def checked(file):
        data = (directory / file).read_bytes()
        if sha256(data).hexdigest() != manifest["artifacts"][file]:
            raise ValueError(f"reference artifact changed: {file}")
        return data

    record = json.loads(checked("chrome-pattern.json"))
    chrome = {}
    results = {"sample": SAMPLE, "browser": record["browser"], "offscreen_software": {}}
    for case in audit["PATTERN_CASES"]:
        with Image.open(BytesIO(checked(f"chrome-{case}.png"))) as image:
            chrome[case] = image.convert("RGB")
        with Image.open(directory / f"apex-{case}.ppm") as image:
            results["offscreen_software"][case] = compare(chrome[case], image.convert("RGB"), case)
    if args.windows:
        exe = args.windows.resolve(strict=True)
        results["executable_sha256"] = sha256(exe.read_bytes()).hexdigest()
        results["native_windows"] = {backend: check_windows(exe, directory, chrome, backend)
                                     for backend in ("software", "dx12", "vulkan")}
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
