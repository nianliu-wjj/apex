"""Read the system cursor over an owned native Galaxy window on Windows."""

import ctypes as c
from ctypes import wintypes as w
import json
from pathlib import Path
import runpy
import subprocess
import sys
import time

win32 = runpy.run_path(str(Path(__file__).with_name("check-native-view-windows.py")))
api, require = win32["api"], win32["require"]
load = api("LoadCursorW", w.HANDLE, w.HINSTANCE, c.c_void_p)
set_pos = api("SetCursorPos", w.BOOL, c.c_int, c.c_int)
get_pos = api("GetCursorPos", w.BOOL, c.POINTER(w.POINT))
from_point = api("WindowFromPoint", w.HWND, w.POINT)


class CursorInfo(c.Structure):
    _fields_ = [("size", w.DWORD), ("flags", w.DWORD), ("handle", w.HANDLE), ("screen", w.POINT)]


cursor_info = api("GetCursorInfo", w.BOOL, c.POINTER(CursorInfo))


def run(exe):
    def wait(predicate, message):
        end = time.monotonic() + 10
        while time.monotonic() < end and child.poll() is None:
            if value := predicate():
                return value
            time.sleep(0.025)
        raise RuntimeError(f"{message}; child exit: {child.poll()}")

    def mouse_matches(point, icon):
        cursor = CursorInfo(c.sizeof(CursorInfo))
        return (cursor_info(c.byref(cursor)) and cursor.flags & 1 and cursor.handle == icon
                and (cursor.screen.x, cursor.screen.y) == (point.x, point.y))

    saved = w.POINT()
    require(get_pos(c.byref(saved)), "read original cursor position")
    hwnd = None
    with subprocess.Popen([exe], stdin=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW) as child:
        try:
            window = wait(lambda: win32["find"](None, "Galaxy \u00b7 wet-ape-7"), "find Galaxy window")
            pid = w.DWORD()
            require(win32["owner"](window, c.byref(pid)) and pid.value == child.pid, "wrong PID")
            hwnd = window
            wait(lambda: win32["visible"](hwnd), "show Galaxy window")
            dpi = win32["get_dpi"](hwnd)
            require(dpi > 0, "read DPI")
            observations = []
            for x, y, icon, name in [(4, 4, 32512, "default"), (72, 44, 32649, "pointer"), (4, 4, 32512, "default")]:
                point = w.POINT(round(x * dpi / 96), round(y * dpi / 96))
                require(win32["origin"](hwnd, c.byref(point)) and from_point(point) == hwnd,
                        "test window is occluded")
                expected = load(None, icon)
                require(expected and set_pos(point.x, point.y), "move cursor into owned window")
                wait(lambda: mouse_matches(point, expected), f"read back {name} cursor")
                observations.append({"client_logical": [x, y], "cursor": name, "windows_resource": icon})
        finally:
            set_pos(saved.x, saved.y)
            if hwnd and child.poll() is None:
                win32["post"](hwnd, 0x0010, 0, 0)  # WM_CLOSE
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait(timeout=5)
    require(child.returncode == 0, "close Galaxy window")
    return {"dpi": dpi, "backend": "Auto", "observations": observations}


if __name__ == "__main__":
    require(len(sys.argv) == 2, "usage: check-galaxy-windows.py EXE")
    api("SetProcessDpiAwarenessContext", w.BOOL, w.HANDLE)(w.HANDLE(-4))
    print(json.dumps(run(str(Path(sys.argv[1]).resolve(strict=True))), indent=2))
