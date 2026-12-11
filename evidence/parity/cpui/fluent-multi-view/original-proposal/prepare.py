"""Copy current app manifest and public API references once; never touch production."""
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MANIFEST = 'crates/apex-app/Cargo.toml'
REFERENCES = [
    'crates/apex-app/src/fluent_i18n.rs', 'crates/apex-app/src/fluent_i18n/binding.rs',
    'crates/apex-app/src/lib.rs', 'crates/apex-app/examples/fluent_view.rs',
    'crates/apex-runtime/src/view.rs', 'crates/apex-runtime/src/desktop.rs',
    'crates/apex-runtime/examples/multi_view.rs', 'scripts/check-native-view-windows.py',
]
identity = {}
for name in [MANIFEST, *REFERENCES]:
    data = (ROOT / name).read_bytes()
    identity[name] = {'bytes': len(data), 'raw_sha256': hashlib.sha256(data).hexdigest(),
                     'lf_sha256': hashlib.sha256(data.replace(b'\r\n', b'\n')).hexdigest()}
    folders = ['base', 'candidate'] if name == MANIFEST else ['reference']
    for folder in folders:
        path = HERE / folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data if folder != 'candidate' else data.replace(b'\r\n', b'\n'))
(HERE / 'base-identity.json').write_bytes((json.dumps({
    'head_at_copy': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT).decode().strip(),
    'files': identity, 'current_api_reference_only': True,
}, indent=2) + '\n').encode())
print(json.dumps({'copied_production_manifest': 1, 'read_only_api_references': len(REFERENCES),
                  'cargo_native_or_production_mutation': False}))
