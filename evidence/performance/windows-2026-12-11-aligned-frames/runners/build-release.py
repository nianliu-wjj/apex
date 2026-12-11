"""Build and freeze the exact checked default release; never replace a prior run."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path.cwd().resolve()
OUT = ROOT / 'target/reference/windows-2026-12-11-aligned-release'
OUT.mkdir(parents=True, exist_ok=False)
checks = ROOT / 'target/reference/benchmark-frames-checks/round-002'
assert all(row['exit_code'] == 0 and row['source_unchanged'] for row in json.loads((checks / 'checks.json').read_bytes()))
expected = json.loads((checks / 'source-before.json').read_bytes())
assert expected == json.loads((checks / 'source-after.json').read_bytes())
def current():
    paths = subprocess.check_output(['rg', '--files', 'crates', 'src'], text=True).splitlines()
    paths = [p.replace('\\', '/') for p in paths if Path(p).suffix in ('.rs', '.wgsl', '.toml')]
    return {p: sha256((ROOT / p).read_bytes()).hexdigest() for p in sorted(set(paths + ['Cargo.toml', 'Cargo.lock']))}
assert current() == expected
(OUT / 'source-before.json').write_bytes((checks / 'source-before.json').read_bytes())
head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
command = ['cargo', 'build', '--locked', '--offline', '-j1', '--release', '-p', 'apex-workbench', '--bin', 'apex-workbench']
with (OUT / 'build.txt').open('xb') as stream:
    result = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT)
after = current()
(OUT / 'source-after.json').write_text(json.dumps(after, indent=2) + '\n', encoding='utf-8')
record = {'command': command, 'exit_code': result.returncode, 'source_unchanged': after == expected,
          'head_at_start': head, 'source_is_dirty': True, 'source_count': len(expected),
          'build_sha256': sha256((OUT / 'build.txt').read_bytes()).hexdigest(),
          'compiler': subprocess.check_output(['rustc', '-Vv'], text=True),
          'windows_version': tuple(sys.getwindowsversion()),
          'architecture': os.environ.get('PROCESSOR_ARCHITECTURE'),
          'profile': 'unmodified Cargo.toml default release profile'}
(OUT / 'build-identity.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
assert after == expected, 'source changed during release build'
if result.returncode:
    sys.exit(result.returncode)
exe = ROOT / 'target/release/apex-workbench.exe'
copy = OUT / exe.name
shutil.copyfile(exe, copy)
assert copy.read_bytes() == exe.read_bytes()
record['binary'] = {'path': copy.relative_to(ROOT).as_posix(), 'bytes': copy.stat().st_size,
                    'sha256': sha256(copy.read_bytes()).hexdigest()}
(OUT / 'build-identity.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
print(json.dumps(record, indent=2), flush=True)
