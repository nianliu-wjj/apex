"""Future freeze after root's stable-source check/build round, with no Cargo execution."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert sys.platform == 'win32' and __debug__ and len(sys.argv) == 3
CHECKS, OUT = (Path(argument).resolve() for argument in sys.argv[1:])
assert CHECKS.is_relative_to(ROOT) and OUT.is_relative_to(ROOT)
records = json.loads((CHECKS / 'checks.json').read_bytes())
assert records and all(record['exit_code'] == 0 and record['source_unchanged'] for record in records)
builds = [record for record in records if 'build' in record['command']
          and '--example' in record['command'] and 'fluent_multi_view' in record['command']]
assert len(builds) == 1
source = (CHECKS / 'source-after.json').read_bytes()
assert source == (CHECKS / 'source-before.json').read_bytes()
for name, expected in json.loads(source).items():
    assert sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
OUT.mkdir(parents=True, exist_ok=False)
original = ROOT / 'target/debug/examples/fluent_multi_view.exe'
frozen = OUT / original.name
shutil.copyfile(original, frozen)
data = frozen.read_bytes()
assert data == original.read_bytes()
(OUT / 'source.json').write_bytes(source)
record = {'sha256': sha256(data).hexdigest(), 'bytes': len(data),
    'source_snapshot_sha256': sha256(source).hexdigest(), 'source_file_count': len(json.loads(source)),
    'win32_helper_sha256': sha256((ROOT / 'scripts/check-native-view-windows.py').read_bytes()).hexdigest(),
    'head': subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip(),
    'dirty_worktree': bool(subprocess.check_output(['git', 'status', '--porcelain'], text=True)),
    'build_command': builds[0]['command'], 'build_exit_code': builds[0]['exit_code'],
    'windows_version': list(sys.getwindowsversion()), 'release_size_acceptance': False}
(OUT / 'binary.json').write_bytes((json.dumps(record, indent=2) + '\n').encode())
print(json.dumps(record, indent=2), flush=True)
