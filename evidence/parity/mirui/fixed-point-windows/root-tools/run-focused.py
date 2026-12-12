from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert sys.platform == 'win32' and len(sys.argv) == 2 and sys.argv[1].isdigit()
OUT = Path(__file__).resolve().parent / f'focused-{int(sys.argv[1]):03d}'
OUT.mkdir(exist_ok=False)
changed = subprocess.check_output(['git', 'diff', '--name-only', '--', 'crates', 'src'], text=True).splitlines()
untracked = subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard', '--', 'crates', 'src'], text=True).splitlines()
owned = sorted({p for p in changed + untracked if p.endswith('.rs')})

def source():
    names = subprocess.check_output(['rg', '--files', 'crates', 'src'], text=True).splitlines()
    paths = {p.replace('\\', '/') for p in names if Path(p).suffix in ('.rs', '.toml', '.wgsl')}
    paths |= {'Cargo.toml', 'Cargo.lock', 'scripts/analyze-benchmark-stages.py'}
    return {p: sha256((ROOT / p).read_bytes()).hexdigest() for p in sorted(paths)}

before = source()
(OUT / 'source-before.json').write_text(json.dumps(before, indent=2) + '\n', encoding='utf-8')
(OUT / 'owned.json').write_text(json.dumps(owned, indent=2) + '\n', encoding='utf-8')
base = ['--locked', '--offline', '-j1']
commands = [
    ('format', ['rustfmt', '--edition', '2024', '--check', '--config', 'skip_children=true', *owned]),
    ('core-debug', ['cargo', 'test', *base, '-p', 'apex-core', '--all-targets', '--all-features']),
    ('core-release-fixed', ['cargo', 'test', *base, '-p', 'apex-core', '--release', '--test', 'fixed_point']),
    ('core-docs', ['cargo', 'test', *base, '-p', 'apex-core', '--all-features', '--doc']),
    ('core-clippy', ['cargo', 'clippy', *base, '-p', 'apex-core', '--all-targets', '--all-features', '--', '-D', 'warnings']),
    ('components-grid-dock', ['cargo', 'test', *base, '-p', 'apex-components', '--all-features', '--test', 'datagrid_windowed', '--test', 'dock_layout', '--', '--test-threads=1']),
    ('components-unit', ['cargo', 'test', *base, '-p', 'apex-components', '--all-features', '--lib']),
]
records = []
for name, args in commands:
    with (OUT / (name + '.raw')).open('xb') as stream:
        result = subprocess.run(args, stdout=stream, stderr=subprocess.STDOUT)
    raw = (OUT / (name + '.raw')).read_bytes()
    after = source()
    (OUT / 'source-after.json').write_text(json.dumps(after, indent=2) + '\n', encoding='utf-8')
    record = {'name': name, 'command': args, 'exit_code': result.returncode,
              'source_unchanged': before == after, 'raw_bytes': len(raw),
              'raw_sha256': sha256(raw).hexdigest()}
    records.append(record)
    (OUT / 'checks.json').write_text(json.dumps(records, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(record), flush=True)
    assert before == after
    if result.returncode:
        print(raw.decode('utf-8', errors='replace')[-10000:], flush=True)
        sys.exit(result.returncode)
print('PASS focused integration; whole-scope/native/FPS remains unaccepted', flush=True)
