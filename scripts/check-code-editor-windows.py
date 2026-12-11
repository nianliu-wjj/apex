"""Check visible Rust syntax pixels and native editing in the owned example."""

from collections import Counter
from contextlib import nullcontext
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import sys
import time

from PIL import ImageGrab

win = runpy.run_path(str(Path(__file__).with_name("check-native-view-windows.py")))
api, require = win["api"], win["require"]
at = api("WindowFromPoint", w.HWND, w.POINT)
map_key = api("MapVirtualKeyW", w.UINT, w.UINT, w.UINT)
TEXT = (28, 35, 47)
COLORS = {"keyword": (29, 80, 152), "number": (119, 84, 0),
          "string": (23, 97, 60), "comment": (71, 85, 105)}


def run(exe, output, backend, source=None, memory=None, jumps=False):
    colors = {**COLORS, "text": TEXT} if source else COLORS

    def wait(probe, reason):
        until = time.monotonic() + 8
        while time.monotonic() < until and app.poll() is None:
            if value := probe():
                return value
            time.sleep(0.025)
        raise RuntimeError(f"{reason}; child exit: {app.poll()}")

    def send(msg, first=0, second=0):
        require(win["post"](hwnd, msg, first, second), f"post {msg:#x}")

    def key(vk):
        flags = 1 | (map_key(vk, 0) << 16) | ((vk in (0x24, 0x2E)) << 24)
        send(0x0100, vk, flags)
        send(0x0101, vk, flags | (3 << 30))

    def click(x, y, release=None):
        coords = px(x) | (px(y) << 16)
        send(0x0200, 0, coords)
        send(0x0201, 1, coords)
        if release:
            coords = px(release[0]) | (px(release[1]) << 16)
            send(0x0200, 1, coords)
        send(0x0202, 0, coords)

    def activate(x):
        # Focus by pointer-down, release away from the button, then invoke by keyboard.
        # This keeps posted clicks from racing with the desktop's real WM_MOUSELEAVE.
        click(x, 260, release=(100, 200))
        time.sleep(0.05)
        key(0x0D)

    def caret(image):
        # After Delete, the row begins with a space. At the start of the
        # code column, a tall, solid foreground column is not a glyph.
        return any(all(image.getpixel((x, y)) == TEXT for y in range(px(4), px(13)))
                   for x in range(px(48), px(52)))

    def shot(name, predicate, needs_caret=False):
        previous = last_image = None

        def observe():
            nonlocal previous, last_image
            bounds, origin = w.RECT(), w.POINT()
            require(win["client"](hwnd, c.byref(bounds)) and win["origin"](hwnd, c.byref(origin)),
                    "read client bounds")
            size = (bounds.right, bounds.bottom)
            corners = [(x, y) for x in (1, size[0] - 2) for y in (1, size[1] - 2)]
            if any(at(w.POINT(origin.x + x, origin.y + y)) != hwnd for x, y in corners):
                return None  # Avoid capturing an occluded window or someone else's content.
            image = ImageGrab.grab((origin.x, origin.y, origin.x + size[0], origin.y + size[1]),
                                   all_screens=True).convert("RGB")
            hits = []
            for row in range(5):
                pixels = Counter(image.crop((px(48), px(22 * row), px(320), px(22 * (row + 1))))
                                 .get_flattened_data())
                counts = {role: pixels[rgb] for role, rgb in colors.items()}
                if jumps:
                    far = image.crop((px(300), px(22 * row), px(420), px(22 * (row + 1))))
                    counts["far_text"] = Counter(far.get_flattened_data())[TEXT]
                hits.append(counts)
            last_image = image
            same = hits == previous  # Avoid sampling a partial software blit.
            previous = hits
            if same and predicate(hits) and (not needs_caret or caret(image)):
                return image, hits
            return None

        try:
            image, hits = wait(observe, f"visible pixels for {name}")
        except RuntimeError as error:
            if last_image is not None:
                with (output / f"unmatched-{name}.png").open("xb") as out:
                    last_image.save(out, format="PNG")
            raise RuntimeError(f"{error}; last palette counts: {previous}") from error
        timing = {"launch_to_match_ms": (time.perf_counter_ns() - started) / 1_000_000}
        if memory:
            timing.update(memory(app.pid))
        file = output / f"{name}.png"
        with file.open("xb") as out:
            image.save(out, format="PNG")
        return {"name": name, "client_px": list(image.size), "palette_pixel_counts_by_row": hits,
                "screenshot_sha256": hashlib.sha256(file.read_bytes()).hexdigest(),
                **(timing if source else {}), **({"caret_at_start": True} if needs_caret else {})}

    hwnd = None
    args = [exe, backend, *(["--file", source] if source else [])]
    started = time.perf_counter_ns()
    with ((output / "process.log").open("xb") if source else nullcontext()) as log, \
            subprocess.Popen(args, stdin=subprocess.DEVNULL, stderr=log,
                          creationflags=subprocess.CREATE_NO_WINDOW) as app:
        try:
            candidate = wait(lambda: win["find"](None, f"Apex Rust editor/{app.pid}"), "find example")
            pid = w.DWORD()
            require(win["owner"](candidate, c.byref(pid)) and pid.value == app.pid, "unexpected PID")
            hwnd = candidate
            if source:
                # Window-manager placement can cascade offscreen across fresh processes.
                # Move only the owned window; do not activate it or move the desktop cursor.
                require(win["resize"](hwnd, w.HWND(-1), 64, 64, 0, 0, 0x0211), "expose editor")
            dpi = win["get_dpi"](hwnd)
            require(dpi > 0, "read DPI")
            px = lambda logical: round(logical * dpi / 96)
            initial = lambda h: (h[1]["comment"] > 0 and h[1]["keyword"] == 0
                                 and h[2]["keyword"] > 0 and h[3]["string"] > 0
                                 and h[4]["number"] > 0)
            observations = [shot("opened", initial)]
            click(49, 11)
            key(0x24)  # Home, then two Delete presses remove /*.
            key(0x2E)
            key(0x2E)
            edited = lambda h: h[1]["keyword"] > 0 and h[1]["number"] > 0 and h[1]["comment"] == 0
            observations.append(shot("edited", edited, needs_caret=bool(source)))
            if source:
                point = w.POINT(px(96), px(55))
                send(0x0200, 0, point.x | (point.y << 16))  # A real WM_MOUSELEAVE can arrive after the click.
                require(win["origin"](hwnd, c.byref(point)), "convert wheel position")
                send(0x020A, ((-720 & 0xffff) << 16), (point.x & 0xffff) | ((point.y & 0xffff) << 16))
                observations.append(shot("scrolled", lambda h: all(
                    row["keyword"] > 0 and row["number"] > 0 and row["comment"] == 0 for row in h)))
                activate(110)
                observations.append(shot("next-page", lambda h: all(
                    row["text"] > 10 and not any(row[role] for role in COLORS) for row in h)))
                if jumps:
                    # Only the final 1024 fixture rows contain ink right of logical x=300.
                    activate(480)
                    observations.append(shot("last-page", lambda h: all(row["far_text"] > 10 for row in h)))
                    activate(380)
                    observations.append(shot("returned", lambda h: edited(h) and h[3]["string"] > 0))
        finally:
            if hwnd and app.poll() is None:
                send(0x0010)
            try:
                app.wait(timeout=5)
            except subprocess.TimeoutExpired:
                app.kill()
                app.wait(timeout=5)
    require(app.returncode == 0, f"close example: exit {app.returncode}")
    return {"dpi": dpi, "backend_requested": backend, "palette_rgb": colors,
            "input": "posted WM_MOUSEMOVE, WM_LBUTTONDOWN/UP, WM_KEYDOWN/UP"
                     + (", WM_MOUSEWHEEL" if source else "") + " to owned window",
            "requested_backend_verified_by_frame_counters": True,
            "observations": observations}


if __name__ == "__main__":
    require(len(sys.argv) == 4 and sys.argv[3] in ("--software", "--gpu"),
            "usage: check-code-editor-windows.py EXAMPLE_EXE NEW_OUTPUT_DIR --software|--gpu")
    api("SetProcessDpiAwarenessContext", w.BOOL, w.HANDLE)(w.HANDLE(-4))
    exe = str(Path(sys.argv[1]).resolve(strict=True))
    output = Path(sys.argv[2])
    output.mkdir(parents=True, exist_ok=False)
    result = run(exe, output, sys.argv[3])
    with (output / "receipt.json").open("x", encoding="utf-8") as receipt:
        json.dump(result, receipt, indent=2)
        receipt.write("\n")
