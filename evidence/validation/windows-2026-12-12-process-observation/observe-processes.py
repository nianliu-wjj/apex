"""Read process names and parent IDs only; no command line, mutation, or WMI."""

import ctypes as c
from ctypes import wintypes as w
import json
from datetime import datetime, timezone


class Entry(c.Structure):
    _fields_ = [("dwSize", w.DWORD), ("cntUsage", w.DWORD), ("th32ProcessID", w.DWORD),
                ("th32DefaultHeapID", c.c_size_t), ("th32ModuleID", w.DWORD), ("cntThreads", w.DWORD),
                ("th32ParentProcessID", w.DWORD), ("pcPriClassBase", w.LONG), ("dwFlags", w.DWORD),
                ("szExeFile", w.WCHAR * 260)]


kernel = c.WinDLL("kernel32", use_last_error=True)
kernel.CreateToolhelp32Snapshot.argtypes = [w.DWORD, w.DWORD]
kernel.CreateToolhelp32Snapshot.restype = w.HANDLE
for name in ("Process32FirstW", "Process32NextW"):
    method = getattr(kernel, name)
    method.argtypes = [w.HANDLE, c.POINTER(Entry)]
    method.restype = w.BOOL
kernel.CloseHandle.argtypes = [w.HANDLE]
kernel.CloseHandle.restype = w.BOOL
handle = kernel.CreateToolhelp32Snapshot(2, 0)
assert handle != c.c_void_p(-1).value
entry = Entry(dwSize=c.sizeof(Entry))
rows = {}
try:
    found = kernel.Process32FirstW(handle, c.byref(entry))
    while found:
        rows[entry.th32ProcessID] = {"pid": entry.th32ProcessID, "parent_pid": entry.th32ParentProcessID,
                                   "exe": entry.szExeFile, "thread_count": entry.cntThreads}
        found = kernel.Process32NextW(handle, c.byref(entry))
finally:
    assert kernel.CloseHandle(handle)
selected = [dict(row, parent_exe=rows.get(row["parent_pid"], {}).get("exe")) for row in rows.values()
            if row["exe"].lower() in ("cargo.exe", "rustc.exe", "rust-lld.exe", "lld-link.exe", "link.exe")]
for row in selected:
    chain, seen, parent = [], set(), row["parent_pid"]
    while parent in rows and parent not in seen and len(chain) < 8:
        seen.add(parent)
        chain.append(rows[parent])
        parent = rows[parent]["parent_pid"]
    row["ancestors"] = chain
print(json.dumps({"observed_utc": datetime.now(timezone.utc).isoformat(), "processes": selected,
                  "files_written": 0, "processes_changed": 0}, indent=2))
