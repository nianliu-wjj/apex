"""Read-only frozen artifact verification; no previous evidence/log/source changes."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]

def sha(data): return hashlib.sha256(data).hexdigest()

manifest = json.loads((HERE / 'manifest.json').read_bytes())
for item in manifest['artifacts']:
    data = (HERE / item['path']).read_bytes()
    assert len(data) == item['bytes'] and sha(data) == item['sha256'], item['path']
assert {item['path'] for item in manifest['artifacts']} == {
    path.relative_to(HERE).as_posix() for path in HERE.rglob('*') if path.is_file() and path.name != 'manifest.json'}
base = json.loads((HERE / 'base-identity.json').read_bytes())
for name, item in base['files'].items():
    assert sha((ROOT / name).read_bytes()) == item['raw_sha256'], name
assert not (ROOT / 'crates/apex-app/examples/fluent_multi_view.rs').exists()
proposal = json.loads((HERE / 'proposal.json').read_bytes())
patch = (HERE / 'changes.patch').read_bytes()
assert len(patch) == proposal['patch']['bytes'] and sha(patch) == proposal['patch']['sha256']
for item in proposal['production_paths']:
    data = (HERE / 'candidate' / item['path']).read_bytes()
    assert len(data) == item['bytes'] and sha(data) == item['sha256'], item['path']
for name in proposal['static_checks']:
    item = json.loads((HERE / 'checks' / (name + '.json')).read_bytes())
    assert item['exit_code'] == 0
    if 'raw_sha256' in item:
        assert sha((HERE / 'checks' / (name + '.raw')).read_bytes()) == item['raw_sha256']
        assert (HERE / 'checks' / (name + '.exit')).read_bytes() == b'0\n'
assert not proposal['rust_typecheck_run'] and not proposal['rust_tests_run'] and not proposal['native_run']
print(json.dumps({'artifacts_verified': len(manifest['artifacts']), 'owned_baseline_and_api_references_unchanged': 9,
    'production_paths': 2, 'static_checks_zero': 4, 'patch_sha256': sha(patch), 'cargo_native_started': False}))
