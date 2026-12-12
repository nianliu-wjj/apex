"""Format one owned Rust source, retaining the preceding failed check."""
from hashlib import sha256
import difflib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
assert len(sys.argv) == 4
previous, output, name = sys.argv[1:]
assert '/' not in previous and '\\' not in previous and '/' not in output and '\\' not in output
path = ROOT / name
assert path.resolve().is_relative_to(ROOT) and path.suffix == '.rs'
OUT = HERE / output
OUT.mkdir(exist_ok=False)
before = path.read_bytes()
expected = json.loads((HERE / previous / 'source-after.json').read_bytes())
assert sha256(before).hexdigest() == expected[name]
(OUT / 'before.rs').write_bytes(before)
command = ['rustfmt', '--edition', '2024', '--config', 'skip_children=true', name]
with (OUT / 'format.raw').open('xb') as raw:
    result = subprocess.run(command, cwd=ROOT, stdout=raw, stderr=subprocess.STDOUT)
after = path.read_bytes()
(OUT / 'after.rs').write_bytes(after)
(OUT / 'root-format.patch').write_text(''.join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True),
                                                                 fromfile='before/' + name, tofile='after/' + name)),
                                      encoding='utf-8', newline='\n')
record = {'path': name, 'command': command, 'before_sha256': sha256(before).hexdigest(),
          'after_sha256': sha256(after).hexdigest(), 'exit_code': result.returncode,
          'raw_sha256': sha256((OUT / 'format.raw').read_bytes()).hexdigest(),
          'prior_failure_raw_sha256': sha256((HERE / previous / 'format.raw').read_bytes()).hexdigest()}
(OUT / 'record.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
print(json.dumps(record), flush=True)
raise SystemExit(result.returncode)
