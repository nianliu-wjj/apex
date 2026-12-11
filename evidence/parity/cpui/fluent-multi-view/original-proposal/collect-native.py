"""Future Windows-only owned-process observation; no performance or pixel acceptance."""
import ctypes as c
from ctypes import wintypes as w
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
import time

ROOT = Path.cwd().resolve()
assert sys.platform == 'win32' and __debug__ and len(sys.argv) == 3 and sys.argv[2].isdigit()
FROZEN = Path(sys.argv[1]).resolve()
assert FROZEN.is_relative_to(ROOT)
EXE = FROZEN / 'fluent_multi_view.exe'
identity = json.loads((FROZEN / 'binary.json').read_bytes())
EXPECTED = identity['sha256']
assert len(EXPECTED) == 64 and sha256(EXE.read_bytes()).hexdigest() == EXPECTED
assert EXE.stat().st_size == identity['bytes']
helper = ROOT / 'scripts/check-native-view-windows.py'
assert sha256(helper.read_bytes()).hexdigest() == identity['win32_helper_sha256']
assert sha256((FROZEN / 'source.json').read_bytes()).hexdigest() == identity['source_snapshot_sha256']
OUT = ROOT / f'target/reference/cpui-fluent-multi-view-checks/native-{int(sys.argv[2]):03d}'
OUT.mkdir(parents=True, exist_ok=False)
WIN = runpy.run_path(str(helper))
records = []
expected_labels = {
    1: ['English', 'Français', 'Updated Français'],
    2: ['English', 'Français', 'Updated Français', 'English', 'After-close English', 'After-close Français'],
}
for backend in ('gpu', 'software'):
    folder = OUT / backend
    folder.mkdir()
    observed = {1: [], 2: []}
    simultaneous = []
    remaining_second = []
    both_seen = False
    with (folder / 'stdout.txt').open('xb') as stdout, (folder / 'stderr.txt').open('xb') as stderr:
        started = time.monotonic()
        app = subprocess.Popen([str(EXE), '--' + backend], cwd=ROOT, stdout=stdout, stderr=stderr,
            stdin=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW)
        while app.poll() is None and time.monotonic() - started < 20:
            current = {}
            for logical in (1, 2):
                title = f'Apex FluentMulti/{logical}/{app.pid}'
                hwnd = WIN['find'](None, title)
                pid = w.DWORD()
                bounds = w.RECT()
                if hwnd and WIN['owner'](hwnd, c.byref(pid)) and pid.value == app.pid and WIN['visible'](hwnd):
                    dpi = WIN['get_dpi'](hwnd)
                    if WIN['client'](hwnd, c.byref(bounds)) and dpi > 0 and bounds.right > 0 and bounds.bottom > 0:
                        sample = {'logical_id': logical, 'hwnd': int(hwnd), 'pid': pid.value, 'title': title,
                            'visible': True, 'dpi': dpi, 'client': [bounds.right, bounds.bottom],
                            't_ms': (time.monotonic() - started) * 1000}
                        observed[logical].append(sample)
                        current[logical] = sample
            if set(current) == {1, 2} and current[1]['hwnd'] != current[2]['hwnd']:
                both_seen = True
                simultaneous.append({'t_ms': current[2]['t_ms'], 'first_hwnd': current[1]['hwnd'],
                                     'second_hwnd': current[2]['hwnd'], 'pid': app.pid})
            if both_seen and set(current) == {2}:
                remaining_second.append(current[2])
            time.sleep(0.01)
        timed_out = app.poll() is None
        if timed_out:
            app.kill()
            app.wait()
    raw = (folder / 'stdout.txt').read_text(encoding='utf-8')
    labels = {1: [], 2: []}
    for match in re.finditer(r'^present window=([12]) label=("(?:[^"\\]|\\.)*") revision=', raw, re.MULTILINE):
        logical, label = int(match.group(1)), json.loads(match.group(2))
        if not labels[logical] or labels[logical][-1] != label:
            labels[logical].append(label)
    quiet = re.search(r'^idle200 revision=(\d+) callbacks_before=(\[[\d, ]+\]) callbacks_after=(\[[\d, ]+\])', raw, re.MULTILINE)
    quiet_unchanged = quiet is not None and json.loads(quiet.group(2)) == json.loads(quiet.group(3))
    prefix = 'PASS shared-fluent actual-two-windows registration-race same-revision idle-200ms local-first-close second-continues closed-weaks backend='
    passed = (app.returncode == 0 and not timed_out and bool(simultaneous) and bool(remaining_second)
        and labels == expected_labels and quiet_unchanged and prefix + ('Gpu' if backend == 'gpu' else 'Software') in raw)
    record = {'backend_requested': backend, 'command': [str(EXE.relative_to(ROOT)), '--' + backend],
        'pid': app.pid, 'exit_code': app.returncode, 'timed_out': timed_out, 'binary_sha256': EXPECTED,
        'elapsed_ms': (time.monotonic() - started) * 1000, 'visible_owned_window_samples': observed,
        'distinct_simultaneous_hwnd_samples': simultaneous, 'second_only_after_both_samples': remaining_second,
        'mounted_label_sequences_from_stdout': labels, 'idle200_callback_counts_unchanged': quiet_unchanged,
        'passed': passed, 'performance_acceptance': False, 'physical_scanout_verified': False,
        'pixel_reference_verified': False}
    (folder / 'result.json').write_bytes((json.dumps(record, ensure_ascii=False, indent=2) + '\n').encode())
    records.append(record)
    print(backend, 'exit=', app.returncode, 'simultaneous=', len(simultaneous),
          'second-only=', len(remaining_second), 'passed=', passed, flush=True)
    assert sha256(EXE.read_bytes()).hexdigest() == EXPECTED
(OUT / 'summary.json').write_bytes((json.dumps({'binary_sha256': EXPECTED, 'records': records,
    'passed': all(record['passed'] for record in records), 'performance_acceptance': False,
    'physical_scanout_verified': False, 'pixel_reference_verified': False}, ensure_ascii=False, indent=2) + '\n').encode())
assert all(record['passed'] for record in records), [(record['backend_requested'], record['exit_code']) for record in records]
