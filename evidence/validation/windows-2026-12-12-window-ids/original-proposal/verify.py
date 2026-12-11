"""Read-only artifact and owned-baseline validation; no log or source mutation."""
import hashlib
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

def sha(data): return hashlib.sha256(data).hexdigest()

manifest = json.loads((HERE / 'manifest.json').read_bytes())
for item in manifest['artifacts']:
    data = (HERE / item['path']).read_bytes()
    assert len(data) == item['bytes'] and sha(data) == item['sha256'], item['path']
tracked = {item['path'] for item in manifest['artifacts']}
actual = {path.relative_to(HERE).as_posix() for path in HERE.rglob('*')
          if path.is_file() and path.name != 'manifest.json'}
assert tracked == actual, (tracked - actual, actual - tracked)
proposal = json.loads((HERE / 'proposal.json').read_bytes())
patch = (HERE / 'changes.patch').read_bytes()
assert len(patch) == proposal['patch']['bytes'] and sha(patch) == proposal['patch']['sha256']
for item in proposal['production_paths']:
    data = (HERE / 'candidate' / item['path']).read_bytes()
    assert len(data) == item['bytes'] and sha(data) == item['sha256'], item['path']
for name, item in json.loads((HERE / 'base-identity.json').read_bytes()).items():
    assert sha((ROOT / name).read_bytes()) == item['raw_sha256'], name
assert not (ROOT / 'crates/apex-platform/src/window_ids_tests.rs').exists()
for name in proposal['static_checks']:
    item = json.loads((HERE / 'checks' / (name + '.json')).read_bytes())
    assert item['exit_code'] == 0
    assert (HERE / 'checks' / (name + '.exit')).read_bytes() == b'0\n'
    assert sha((HERE / 'checks' / (name + '.raw')).read_bytes()) == item['raw_sha256']
tests = re.findall(r'#\[test\]\s*fn (\w+)',
    (HERE / 'candidate/crates/apex-platform/src/window_ids_tests.rs').read_text(encoding='utf-8'))
assert tests == proposal['rust_test_cases_prepared'] and len(tests) == 12
identity = json.loads((HERE / 'reference-winit/identity.json').read_bytes())
assert sha(Path(identity['local_path']).read_bytes()) == identity['full_source_sha256']
assert not proposal['rust_tests_run'] and not proposal['rust_typecheck_run']
assert not proposal['native_tests_run'] and not proposal['production_modified']
assert not proposal['cargo_or_native_started']
print(json.dumps({'artifacts_verified': len(tracked), 'production_paths': 4,
    'owned_baseline_and_callers_unchanged': 9, 'static_checks_zero': 4,
    'prepared_not_executed_rust_tests': len(tests), 'patch_sha256': sha(patch),
    'production_cargo_native_modified_or_started': False}))
