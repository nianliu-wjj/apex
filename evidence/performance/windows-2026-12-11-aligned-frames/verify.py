"""Read fixed instrumentation artifacts and actual source blobs; do not rerun or refresh checks."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
PREFIX = 'evidence/performance/windows-2026-12-11-aligned-frames'
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--git', choices=['index', 'head'])
args = parser.parse_args()
assert __debug__, 'assertions are required'
objects = {}
if args.git:
    if args.git == 'index':
        raw = subprocess.check_output(['git', 'ls-files', '--stage', '-z', '--', PREFIX, 'src/app.rs', 'src/app/benchmark_frames.rs', 'scripts/analyze-benchmark-frames.py'], cwd=ROOT)
        for entry in raw.split(b'\0'):
            if entry:
                metadata, path = entry.split(b'\t')
                mode, digest, stage = metadata.split()
                assert stage == b'0'
                objects[path.decode()] = digest.decode()
    else:
        raw = subprocess.check_output(['git', 'ls-tree', '-rz', 'HEAD', '--', PREFIX, 'src/app.rs', 'src/app/benchmark_frames.rs', 'scripts/analyze-benchmark-frames.py'], cwd=ROOT)
        for entry in raw.split(b'\0'):
            if entry:
                metadata, path = entry.split(b'\t')
                mode, kind, digest = metadata.split()
                assert kind == b'blob'
                objects[path.decode()] = digest.decode()
def read(path):
    if args.git:
        assert path in objects, 'missing Git artifact: ' + path
        return subprocess.check_output(['git', 'cat-file', 'blob', objects[path]], cwd=ROOT)
    return (ROOT / path).read_bytes()
def artifact(path):
    return read(PREFIX + '/' + path)
manifest_bytes = artifact('manifest.json')
digest = sha256(manifest_bytes).hexdigest()
assert artifact('manifest.sha256').decode().strip() == digest
manifest = json.loads(manifest_bytes)['artifacts']
expected = {row['path'] for row in manifest} | {'manifest.json', 'manifest.sha256'}
actual = {path.removeprefix(PREFIX + '/') for path in objects if path.startswith(PREFIX + '/')} if args.git else {path.relative_to(ROOT / PREFIX).as_posix() for path in (ROOT / PREFIX).rglob('*') if path.is_file()}
assert actual == expected, 'artifact membership differs'
for row in manifest:
    data = artifact(row['path'])
    assert len(data) == row['bytes'] and sha256(data).hexdigest() == row['sha256'], row['path']
source = json.loads(artifact('source-manifest.json'))
for row in source:
    assert sha256(artifact('source/raw/' + row['path'])).hexdigest() == row['raw_sha256']
    assert sha256(read(row['path']).replace(b'\r\n', b'\n')).hexdigest() == row['lf_sha256'], row['path']
first = json.loads(artifact('raw/round-001/checks.json'))
assert len(first) == 1 and first[0]['exit_code'] == 101 and first[0]['source_unchanged']
final = json.loads(artifact('raw/round-002/checks.json'))
assert len(final) == 4 and all(row['exit_code'] == 0 and row['source_unchanged'] for row in final)
for round_name, checks in [('round-001', first), ('round-002', final)]:
    before = json.loads(artifact('raw/' + round_name + '/source-before.json'))
    assert len(before) == 674 and before == json.loads(artifact('raw/' + round_name + '/source-after.json'))
    for row in checks:
        assert sha256(artifact('raw/' + round_name + '/' + row['name'] + '.txt')).hexdigest() == row['raw_sha256']
print(json.dumps({'passed': True, 'read_only': True, 'storage': args.git or 'worktree',
    'artifacts': len(manifest), 'manifest_sha256': digest,
    'owned_sources': len(source), 'historical_source_count': 674, 'native_or_cargo_run': False}, indent=2))
