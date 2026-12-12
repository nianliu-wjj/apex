"""Exercise the owned native_view example against real Windows child HWNDs."""

import ctypes as c
from ctypes import wintypes as w
import subprocess
import sys
import time

user32 = c.WinDLL("user32", use_last_error=True)


def api(name, result, *arguments):
    call = getattr(user32, name)
    call.restype = result
    call.argtypes = arguments
    return call


find = api("FindWindowW", w.HWND, w.LPCWSTR, w.LPCWSTR)
find_child = api("FindWindowExW", w.HWND, w.HWND, w.HWND, w.LPCWSTR, w.LPCWSTR)
owner = api("GetWindowThreadProcessId", w.DWORD, w.HWND, c.POINTER(w.DWORD))
visible = api("IsWindowVisible", w.BOOL, w.HWND)
is_window = api("IsWindow", w.BOOL, w.HWND)
get_dpi = api("GetDpiForWindow", w.UINT, w.HWND)
rect = api("GetWindowRect", w.BOOL, w.HWND, c.POINTER(w.RECT))
client = api("GetClientRect", w.BOOL, w.HWND, c.POINTER(w.RECT))
origin = api("ClientToScreen", w.BOOL, w.HWND, c.POINTER(w.POINT))
resize = api("SetWindowPos", w.BOOL, w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT)
post = api("PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def run(exe, flags, fail=False):
    args = [exe, *flags, *(["--fail-adapter"] if fail else [])]
    with subprocess.Popen(args, stdin=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW) as app:
        def wait(predicate, message):
            end = time.monotonic() + 20
            while time.monotonic() < end and app.poll() is None:
                if result := predicate():
                    return result
                time.sleep(0.025)
            raise RuntimeError(f"{message}; child exit: {app.poll()}")

        def phase(name):
            return find(None, f"Apex NativeView/{app.pid}/{name}")

        def child():
            return find_child(parent, None, "WRY_WEBVIEW", None)

        def scale(n):
            return int(n * dpi / 96 + 0.5)

        def width(logical):
            outer, inner = w.RECT(), w.RECT()
            require(rect(parent, c.byref(outer)) and client(parent, c.byref(inner)), "parent bounds")
            new_width = scale(logical) + (outer.right - outer.left) - inner.right
            # Do not move, reorder or activate the owned probe window.
            require(resize(parent, None, 0, 0, new_width, outer.bottom - outer.top, 0x16), "resize")

        def positioned(window, padding):
            bounds, point = w.RECT(), w.POINT()
            require(rect(window, c.byref(bounds)) and origin(parent, c.byref(point)), "child bounds")
            actual = (bounds.left - point.x, bounds.top - point.y,
                      bounds.right - point.x, bounds.bottom - point.y)
            return actual == tuple(scale(n) for n in (padding, padding, padding + 224, padding + 88))

        try:
            state = "unavailable" if fail else "native"
            parent = wait(lambda: phase(state), f"initial {state}")
            pid = w.DWORD()
            require(owner(parent, c.byref(pid)) and pid.value == app.pid, "unexpected parent")
            dpi = get_dpi(parent)
            require(dpi > 0, "window DPI unavailable")
            if fail:
                require(not child(), "a failed adapter must not show a child")
                print(f"forced adapter failure: state={state}; no WRY_WEBVIEW; DPI={dpi}")
            else:
                first = wait(child, "direct native child HWND")
                wait(lambda: visible(first) and positioned(first, 12), "visible initial rectangle")
                require(not find_child(parent, first, "WRY_WEBVIEW", None), "duplicate child")
                width(480)
                wait(lambda: child() == first and visible(first) and positioned(first, 24),
                     "move the original child without replacing it")
                width(200)
                wait(lambda: phase("fallback") == parent and child() == first and not visible(first),
                     "clipping hides but retains the original child")
                width(360)
                wait(lambda: phase("native") == parent and child() == first and visible(first)
                     and positioned(first, 12), "restore the original child")
                width(136)
                wait(lambda: phase("collapsed") == parent and not child() and not is_window(first),
                     "unmount must destroy the child HWND while retaining the parent")
                width(360)
                new = wait(lambda: (phase("native") == parent and child()) or None, "remount")
                wait(lambda: visible(new) and positioned(new, 12), "remounted native child")
                print(f"{flags or ['--software']}: DPI={dpi}; direct child {first:#x}, "
                      f"moved, hidden, restored, destroyed; remounted {new:#x}")
            require(post(parent, 0x0010, 0, 0), "WM_CLOSE")
            require(app.wait(timeout=10) == 0, "sample app exited unsuccessfully")
        finally:
            if app.poll() is None:
                app.terminate()


if __name__ == "__main__":
    require(len(sys.argv) >= 2, "usage: check-native-view-windows.py EXE [--gpu]")
    api("SetProcessDpiAwarenessContext", w.BOOL, w.HANDLE)(w.HANDLE(-4))
    run(sys.argv[1], sys.argv[2:])
    run(sys.argv[1], sys.argv[2:], fail=True)
