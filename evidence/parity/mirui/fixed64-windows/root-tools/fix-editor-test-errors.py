"""Preserve the actual Clippy failure and retain exact error-kind assertions."""
from hashlib import sha256
import difflib
import json
from pathlib import Path

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / 'editor-test-error-fix-001'
OUT.mkdir(exist_ok=False)
name = 'crates/apex-editor/tests/large_text_edit.rs'
path = ROOT / name
before = path.read_bytes()
expected = json.loads((HERE / 'quality-004/source-after.json').read_bytes())
assert sha256(before).hexdigest() == expected[name]
after = before
cases = [(b'2, &mut [0; 4]', b'InvalidData'), (b'11, &mut []', b'InvalidInput'),
         (b'0, &mut [0; 2]', b'InvalidData'), (b'0, &mut [0; 8]', b'InvalidData')]
for args, error in cases:
    old = b'edit.read_utf8_at(' + args + b').unwrap_err().kind(),\n        ErrorKind::' + error
    new = b'edit.read_utf8_at(' + args + b').err().map(|error| error.kind()),\n        Some(ErrorKind::' + error + b')'
    assert after.count(old) == 1
    after = after.replace(old, new)
for label, raw in [('before', before), ('after', after)]:
    artifact = OUT / label / name
    artifact.parent.mkdir(parents=True, exist_ok=True)
    artifact.write_bytes(raw)
(OUT / 'root-fix.patch').write_text(''.join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True),
                                                              fromfile='before/' + name, tofile='after/' + name)),
                                   encoding='utf-8', newline='\n')
path.write_bytes(after)
record = {'path': name, 'before_sha256': sha256(before).hexdigest(), 'after_sha256': sha256(after).hexdigest(),
          'change': 'preserve four exact Err-kind expectations; unexpected Ok continues to fail instead of using forbidden unwrap_err',
          'clippy_failure_raw_sha256': sha256((HERE / 'quality-004/clippy.raw').read_bytes()).hexdigest()}
(OUT / 'record.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
print(json.dumps(record), flush=True)
