from hashlib import sha256
import json
from pathlib import Path
import subprocess

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / 'watermark-loop-format-001'
OUT.mkdir(exist_ok=False)
name = 'crates/apex-components/src/widgets/watermark.rs'
path = ROOT / name
before = path.read_bytes()
expected = json.loads((HERE / 'quality-002/source-after.json').read_bytes())
assert sha256(before).hexdigest() == expected[name]
(OUT / 'before.rs').write_bytes(before)
with (OUT / 'format.raw').open('xb') as raw:
    result = subprocess.run(['rustfmt', '--edition', '2024', '--config', 'skip_children=true', name],
                            cwd=ROOT, stdout=raw, stderr=subprocess.STDOUT)
after = path.read_bytes()
(OUT / 'after.rs').write_bytes(after)
record = {'path': name, 'before_sha256': sha256(before).hexdigest(), 'after_sha256': sha256(after).hexdigest(),
          'exit_code': result.returncode, 'raw_sha256': sha256((OUT / 'format.raw').read_bytes()).hexdigest(),
          'prior_failure_raw_sha256': sha256((HERE / 'quality-002/format.raw').read_bytes()).hexdigest()}
(OUT / 'record.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
print(json.dumps(record), flush=True)
raise SystemExit(result.returncode)
