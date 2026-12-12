"""Preserve the actual Clippy failure and remove one range-index loop."""
from hashlib import sha256
import difflib
import json
from pathlib import Path

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / 'watermark-loop-fix-001'
OUT.mkdir(exist_ok=False)
name = 'crates/apex-components/src/widgets/watermark.rs'
path = ROOT / name
before = path.read_bytes()
expected = json.loads((HERE / 'quality-001/source-after.json').read_bytes())
assert sha256(before).hexdigest() == expected[name]
old = (b'            for channel in 0..3 {\n'
       b'                rgba[channel] +=\n'
       b'                    f64::from(tile.bitmap.bytes()[at + channel]) / 255.0 * alpha * wx * wy;\n'
       b'            }')
new = (b'            for (channel, value) in rgba.iter_mut().enumerate().take(3) {\n'
       b'                *value +=\n'
       b'                    f64::from(tile.bitmap.bytes()[at + channel]) / 255.0 * alpha * wx * wy;\n'
       b'            }')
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
          'change': 'iterate the same three RGBA channels in the same order; preserve floating point expression and alpha accumulation',
          'clippy_failure_raw_sha256': sha256((HERE / 'quality-001/clippy.raw').read_bytes()).hexdigest()}
(OUT / 'record.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
print(json.dumps(record), flush=True)
