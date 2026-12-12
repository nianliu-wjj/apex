"""Serial actual Windows checks with a complete source identity guard."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert sys.platform == 'win32' and len(sys.argv) in (2, 3) and sys.argv[1].isdigit()
scope = sys.argv[2] if len(sys.argv) == 3 else 'full'
assert scope in ('full', 'check')
OUT = Path(__file__).resolve().parent / f'workspace-{int(sys.argv[1]):03d}'
OUT.mkdir(exist_ok=False)

def source():
    names = subprocess.check_output(['rg', '--files', 'crates', 'src'], text=True).splitlines()
    paths = {name.replace('\\', '/') for name in names if Path(name).suffix in ('.rs', '.toml', '.wgsl')}
    paths |= {'Cargo.toml', 'Cargo.lock', 'scripts/analyze-benchmark-stages.py'}
    return {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(paths)}

changed = subprocess.check_output(['git', 'diff', '--name-only', '--', 'crates', 'src'], text=True).splitlines()
untracked = subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard', '--', 'crates', 'src'], text=True).splitlines()
owned = sorted({name for name in changed + untracked if name.endswith('.rs')})
before = source()
(OUT / 'source-before.json').write_text(json.dumps(before, indent=2) + '\n', encoding='utf-8')
(OUT / 'owned.json').write_text(json.dumps(owned, indent=2) + '\n', encoding='utf-8')
base = ['--locked', '--offline', '-j1']
commands = [
    ('format', ['rustfmt', '--edition', '2024', '--check', '--config', 'skip_children=true', *owned]),
    ('type-check', ['cargo', 'check', *base, '--workspace', '--all-targets', '--all-features']),
    ('core-release-fixed', ['cargo', 'test', *base, '-p', 'apex-core', '--release', '--test', 'fixed_point', '--test', 'fixed64', '--test', 'fixed64_independent']),
    ('regression-tests', ['cargo', 'test', *base, '--workspace', '--all-targets', '--all-features']),
    ('clippy', ['cargo', 'clippy', *base, '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings']),
    ('documentation-tests', ['cargo', 'test', *base, '--workspace', '--all-features', '--doc']),
    ('dock-native-build', ['cargo', 'build', *base, '-p', 'apex-runtime', '--example', 'viva_dock']),
]
if scope == 'check':
    commands = commands[:2]
records = []
for name, args in commands:
    with (OUT / (name + '.raw')).open('xb') as stream:
        result = subprocess.run(args, stdout=stream, stderr=subprocess.STDOUT)
    raw = (OUT / (name + '.raw')).read_bytes()
    after = source()
    (OUT / 'source-after.json').write_text(json.dumps(after, indent=2) + '\n', encoding='utf-8')
    record = {'name': name, 'command': args, 'exit_code': result.returncode,
              'source_unchanged': before == after, 'source_count': len(before),
              'raw_bytes': len(raw), 'raw_sha256': sha256(raw).hexdigest()}
    records.append(record)
    (OUT / 'checks.json').write_text(json.dumps(records, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(record), flush=True)
    assert before == after
    if result.returncode:
        print(raw.decode('utf-8', errors='replace')[-15000:], flush=True)
        raise SystemExit(result.returncode)
print('PASS workspace ' + scope + '; complete upstream/native/FPS scope remains unaccepted', flush=True)
