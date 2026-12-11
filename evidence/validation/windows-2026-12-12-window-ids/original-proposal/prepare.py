"""Copy only the currently applied platform baseline; never refresh another candidate."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
paths = ['crates/apex-platform/src/multi_window.rs',
         'crates/apex-platform/src/dispatcher.rs',
         'crates/apex-platform/src/multi_window_tests.rs']
callers = ['crates/apex-platform/src/desktop_tests.rs',
           'crates/apex-platform/src/dispatcher_tests.rs',
           'crates/apex-platform/tests/window_slots.rs',
           'crates/apex-runtime/tests/m5_pacer_multiwindow.rs',
           'crates/apex-runtime/examples/multi_view.rs',
           'crates/apex-runtime/examples/multi_view_failure.rs']
identity = {}
for name in paths + callers:
    data = (ROOT / name).read_bytes()
    identity[name] = {'bytes': len(data), 'raw_sha256': hashlib.sha256(data).hexdigest(),
                     'lf_sha256': hashlib.sha256(data.replace(b'\r\n', b'\n')).hexdigest()}
    folders = ['base', 'candidate'] if name in paths else ['reference-callers']
    for folder in folders:
        path = HERE / folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data if folder != 'candidate' else data.replace(b'\r\n', b'\n'))
(HERE / 'base-identity.json').write_bytes((json.dumps(identity, indent=2) + '\n').encode())
print(json.dumps({'current_platform_sources': len(paths), 'read_only_callers': len(callers),
                  'production_changed': False, 'cargo_or_native_started': False}))
