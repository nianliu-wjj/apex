from hashlib import sha256
import difflib
import json
from pathlib import Path
import subprocess

ROOT = Path.cwd().resolve()
OUT = Path(__file__).resolve().parent / 'fixed64-format-001'
OUT.mkdir(exist_ok=False)
names = ['crates/apex-core/src/fixed64.rs', 'crates/apex-core/tests/fixed64.rs']
for name in names:
    path = OUT / 'before' / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes((ROOT / name).read_bytes())
args = ['rustfmt', '--edition', '2024', '--config', 'skip_children=true', *names]
with (OUT / 'format.raw').open('xb') as stream:
    result = subprocess.run(args, stdout=stream, stderr=subprocess.STDOUT)
assert result.returncode == 0
patch = []
rows = []
for name in names:
    before = (OUT / 'before' / name).read_bytes()
    after = (ROOT / name).read_bytes()
    path = OUT / 'after' / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(after)
    patch.extend(difflib.unified_diff(before.decode().replace('\r\n', '\n').splitlines(True),
                                     after.decode().replace('\r\n', '\n').splitlines(True),
                                     fromfile='a/' + name, tofile='b/' + name))
    rows.append({'path': name, 'before_raw_sha256': sha256(before).hexdigest(),
                 'after_raw_sha256': sha256(after).hexdigest()})
(OUT / 'root-format.patch').write_bytes(''.join(patch).encode())
report = {'command': args, 'exit_code': result.returncode, 'sources': rows,
          'prior_attempt': 'workspace-001 formatter exit1; no Cargo command executed.',
          'actual_rust_tests': 'pending'}
(OUT / 'command.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
print(json.dumps(report), flush=True)
