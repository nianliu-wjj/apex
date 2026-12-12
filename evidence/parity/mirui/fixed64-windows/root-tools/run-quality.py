"""Continue actual quality checks before repeating the complete verified pipeline."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
assert sys.platform == 'win32' and len(sys.argv) == 2 and sys.argv[1].isdigit()
OUT = HERE / ('quality-' + f'{int(sys.argv[1]):03d}')
OUT.mkdir(exist_ok=False)

def sources():
    names = subprocess.check_output(['rg', '--files', 'crates', 'src'], text=True).splitlines()
    paths = {name.replace('\\', '/') for name in names if Path(name).suffix in ('.rs', '.toml', '.wgsl')}
    paths |= {'Cargo.toml', 'Cargo.lock', 'scripts/analyze-benchmark-stages.py'}
    return {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(paths)}

before = sources()
(OUT / 'source-before.json').write_text(json.dumps(before, indent=2) + '\n', encoding='utf-8')
changed = subprocess.check_output(['git', 'diff', '--name-only', '--', 'crates', 'src'], text=True).splitlines()
untracked = subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard', '--', 'crates', 'src'], text=True).splitlines()
owned = sorted({name for name in changed + untracked if name.endswith('.rs')})
commands = [('format', ['rustfmt', '--edition', '2024', '--check', '--config', 'skip_children=true', *owned]),
            ('clippy', ['cargo', 'clippy', '--locked', '--offline', '-j1', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings']),
            ('documentation-tests', ['cargo', 'test', '--locked', '--offline', '-j1', '--workspace', '--all-features', '--doc']),
            ('dock-native-build', ['cargo', 'build', '--locked', '--offline', '-j1', '-p', 'apex-runtime', '--example', 'viva_dock'])]
records = []
for name, command in commands:
    with (OUT / (name + '.raw')).open('xb') as raw:
        process = subprocess.run(command, cwd=ROOT, stdout=raw, stderr=subprocess.STDOUT)
    data = (OUT / (name + '.raw')).read_bytes()
    after = sources()
    (OUT / 'source-after.json').write_text(json.dumps(after, indent=2) + '\n', encoding='utf-8')
    record = {'name': name, 'command': command, 'exit_code': process.returncode, 'source_unchanged': before == after,
              'source_count': len(before), 'raw_bytes': len(data), 'raw_sha256': sha256(data).hexdigest()}
    records.append(record)
    (OUT / 'checks.json').write_text(json.dumps(records, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(record), flush=True)
    assert before == after
    if process.returncode:
        print(data.decode('utf-8', errors='replace')[-12000:], flush=True)
        raise SystemExit(process.returncode)
print('PASS current quality; complete upstream/native/FPS scope remains unaccepted', flush=True)
