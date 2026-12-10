"""Check the cursor and optional key activation in an owned Galaxy window."""

import ctypes as c
from ctypes import wintypes as w
import json
from pathlib import Path
from queue import Empty, Queue
import runpy
import subprocess
import sys
from threading import Thread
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


def check_keys(hwnd, child):
    events = Queue()

    def read():
        for line in child.stdout:
            events.put(line.strip())
        events.put(None)

    Thread(target=read, daemon=True).start()
    scan_code = api("MapVirtualKeyW", w.UINT, w.UINT, w.UINT)
    observations = []
    for key, vk, release, repeat, clicks in [
        ("Tab", 9, False, False, 0),
        ("Tab", 9, True, False, 0),
        ("Space", 32, False, False, 0),
        ("Space", 32, False, True, 0),
        ("Space", 32, True, False, 1),
        ("Enter", 13, False, False, 1),
        ("Enter", 13, False, True, 1),
        ("Enter", 13, True, False, 0),
    ]:
        flags = 1 | (scan_code(vk, 0) << 16) | ((repeat or release) << 30) | (release << 31)
        kind = "up" if release else "repeat" if repeat else "down"
        require(win32["post"](hwnd, 0x0101 if release else 0x0100, vk, flags), f"post {key} {kind}")
        try:
            event = events.get(timeout=5.0 if clicks else 0.3)
        except Empty:
            require(not clicks, f"no click at {key} {kind}")
            count = 0
        else:
            require(event == "activate" and clicks == 1, f"unexpected {event!r} at {key} {kind}")
            count = 1
        observations.append({"key": key, "event": kind, "activations": count})
    return observations


def run(exe, keyboard):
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
    with subprocess.Popen([exe, *(["--probe"] if keyboard else [])], stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE if keyboard else None, text=True,
                          creationflags=subprocess.CREATE_NO_WINDOW) as child:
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
            if keyboard:
                foreground = api("GetForegroundWindow", w.HWND)
                wait(lambda: foreground() == hwnd, "focus owned Galaxy window")
                keystrokes = check_keys(hwnd, child)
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
    receipt = {"dpi": dpi, "backend": "Auto", "observations": observations}
    if keyboard:
        receipt.update(input="posted WM_KEYDOWN / WM_KEYUP", keyboard=keystrokes)
    return receipt


if __name__ == "__main__":
    require(sys.argv[2:] in ([], ["--keyboard"]) and len(sys.argv) >= 2,
            "usage: check-galaxy-windows.py EXE [--keyboard]")
    api("SetProcessDpiAwarenessContext", w.BOOL, w.HANDLE)(w.HANDLE(-4))
    print(json.dumps(run(str(Path(sys.argv[1]).resolve(strict=True)), len(sys.argv) == 3), indent=2))
