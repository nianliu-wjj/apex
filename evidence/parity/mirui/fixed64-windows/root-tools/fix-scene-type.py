"""Preserve the actual Clippy failure and remove one redundant type annotation."""
from hashlib import sha256
import difflib
import json
from pathlib import Path

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / 'scene-type-fix-001'
OUT.mkdir(exist_ok=False)
name = 'crates/apex-scene/src/graph.rs'
path = ROOT / name
before = path.read_bytes()
expected = json.loads((HERE / 'workspace-002/source-after.json').read_bytes())
assert sha256(before).hexdigest() == expected[name]
old = b'let mut units: Vec<(i32, (usize, u64, usize), Vec<PaintItem>)> = Vec::new();'
new = b'let mut units = Vec::new();'
assert before.count(old) == 1
after = before.replace(old, new)
for label, raw in [('before', before), ('after', after)]:
    artifact = OUT / label / name
    artifact.parent.mkdir(parents=True, exist_ok=True)
    artifact.write_bytes(raw)
difference = ''.join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True),
                                         fromfile='before/' + name, tofile='after/' + name))
(OUT / 'root-fix.patch').write_text(difference, encoding='utf-8', newline='\n')
path.write_bytes(after)
record = {'path': name, 'before_sha256': sha256(before).hexdigest(), 'after_sha256': sha256(after).hexdigest(),
          'change': 'remove one redundant local Vec type annotation; preserve inference, ordering and draw operations',
          'clippy_failure_raw_sha256': sha256((HERE / 'workspace-002/clippy.raw').read_bytes()).hexdigest()}
(OUT / 'record.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
print(json.dumps(record), flush=True)
