from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
ORIGINAL = ROOT / 'target/reference/mirui-fixed-point-proposed'
REVIEW = ROOT / 'target/reference/mirui-fixed-root-review/revision-002'
OUT = Path(__file__).resolve().parent / 'mirui-fixed-001'
OUT.mkdir(exist_ok=False)
raw = (REVIEW / 'artifact-manifest.json').read_bytes()
assert sha256(raw).hexdigest() == 'ed493f5362c493a6417138a9ca61b329811d0eeec5340543c5feca6f75bfbda5'
manifest = json.loads(raw)
expected = {row['path'] for row in manifest['files']}
assert len(expected) == len(manifest['files']) == 28
assert {p.relative_to(REVIEW).as_posix() for p in REVIEW.rglob('*') if p.is_file()} == expected | {'artifact-manifest.json'}
for row in manifest['files']:
    data = (REVIEW / row['path']).read_bytes()
    assert len(data) == row['bytes_raw'] and sha256(data).hexdigest() == row['sha256_raw'], row['path']
    assert sha256(data.replace(b'\r\n', b'\n')).hexdigest() == row['sha256_lf'], row['path']
assert sha256((ORIGINAL / 'artifact-manifest.json').read_bytes()).hexdigest() == '1da32b31f79e57044842515267a1bb4bfa97705da6e4cd94a5d264dfd329ac87'
source = json.loads((ORIGINAL / 'source-identity.json').read_bytes())
for row in source['apex_base']:
    assert sha256((ROOT / row['path']).read_bytes()).hexdigest() == row['sha256_raw'], row['path']
PATHS = ['crates/apex-core/src/lib.rs', 'crates/apex-core/src/geometry.rs',
         'crates/apex-core/src/fixed.rs', 'crates/apex-core/tests/fixed_point.rs']
for path in PATHS:
    current = ROOT / path
    if current.exists():
        dest = OUT / 'before' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(current.read_bytes())
    else:
        assert path in PATHS[2:]
PATCH = REVIEW / 'corrections/format-and-debug-coverage.cumulative.patch'
assert sha256(PATCH.read_bytes()).hexdigest() == '0b5b7ef7a7541a678f61466dc816d5b9085fbe72ad371ba5e15086035a524b16'
records = []
for name, args in [('apply-check', ['git', 'apply', '--check', str(PATCH)]),
                   ('apply', ['git', 'apply', str(PATCH)])]:
    with (OUT / (name + '.stdout.raw')).open('xb') as stdout, (OUT / (name + '.stderr.raw')).open('xb') as stderr:
        result = subprocess.run(args, stdout=stdout, stderr=stderr)
    record = {'command': args, 'exit_code': result.returncode,
              'stdout_sha256': sha256((OUT / (name + '.stdout.raw')).read_bytes()).hexdigest(),
              'stderr_sha256': sha256((OUT / (name + '.stderr.raw')).read_bytes()).hexdigest()}
    records.append(record)
    (OUT / 'commands.json').write_text(json.dumps(records, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(record), flush=True)
    if result.returncode:
        sys.exit(result.returncode)
identities = []
for path in PATHS:
    data = (ROOT / path).read_bytes()
    assert data.replace(b'\r\n', b'\n') == (REVIEW / 'corrections/rawfiles' / path).read_bytes().replace(b'\r\n', b'\n'), path
    dest = OUT / 'after' / path
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
    identities.append({'path': path, 'raw_sha256': sha256(data).hexdigest(),
                       'lf_sha256': sha256(data.replace(b'\r\n', b'\n')).hexdigest()})
(OUT / 'identities.json').write_text(json.dumps(identities, indent=2) + '\n', encoding='utf-8')
print('APPLIED; actual debug/release/tests/Clippy pending', flush=True)
