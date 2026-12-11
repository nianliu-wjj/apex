"""Freeze sources and retain each opt-in frame-export check without overwrites."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert __debug__ and sys.platform == 'win32' and len(sys.argv) == 2 and sys.argv[1].isdigit()
OUT = ROOT / f'target/reference/benchmark-frames-checks/round-{int(sys.argv[1]):03d}'
OUT.mkdir(parents=True, exist_ok=False)

def source():
    paths = subprocess.check_output(['rg', '--files', 'crates', 'src'], text=True).splitlines()
    paths = [p.replace('\\', '/') for p in paths if Path(p).suffix in ('.rs', '.wgsl', '.toml')]
    return {p: sha256((ROOT / p).read_bytes()).hexdigest()
            for p in sorted(set(paths + ['Cargo.toml', 'Cargo.lock']))}

before = source()
(OUT / 'source-before.json').write_text(json.dumps(before, indent=2) + '\n', encoding='utf-8')
commands = [
    ('workbench-tests', ['cargo', 'test', '--locked', '--offline', '-j1', '-p', 'apex-workbench', '--all-targets', '--all-features']),
    ('workbench-clippy', ['cargo', 'clippy', '--locked', '--offline', '-j1', '-p', 'apex-workbench', '--all-targets', '--all-features', '--', '-D', 'warnings']),
    ('owned-format', ['rustfmt', '--edition', '2024', '--check', '--config', 'skip_children=true', 'src/app.rs', 'src/app/benchmark_frames.rs']),
    ('analyzer-self-test', ['python', '-B', 'scripts/analyze-benchmark-frames.py', '--self-test']),
]
records = []
for name, command in commands:
    with (OUT / (name + '.txt')).open('xb') as stream:
        result = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT)
    after = source()
    (OUT / 'source-after.json').write_text(json.dumps(after, indent=2) + '\n', encoding='utf-8')
    records.append({'name': name, 'command': command, 'exit_code': result.returncode,
                    'source_unchanged': before == after,
                    'raw_sha256': sha256((OUT / (name + '.txt')).read_bytes()).hexdigest()})
    (OUT / 'checks.json').write_text(json.dumps(records, indent=2) + '\n', encoding='utf-8')
    print(name, 'exit=', result.returncode, 'stable=', before == after, flush=True)
    assert before == after, 'source changed during checks'
    if result.returncode:
        print((OUT / (name + '.txt')).read_text(encoding='utf-8')[-7000:], flush=True)
        sys.exit(result.returncode)
print('PASS stable source', len(before), 'files', flush=True)
