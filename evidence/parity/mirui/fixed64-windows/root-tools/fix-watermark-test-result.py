"""Preserve the real Clippy test failure and propagate the fixture error."""
from hashlib import sha256
import difflib
import json
from pathlib import Path

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / 'watermark-test-result-fix-001'
OUT.mkdir(exist_ok=False)
name = 'crates/apex-components/src/widgets/watermark/tests.rs'
path = ROOT / name
before = path.read_bytes()
expected = json.loads((HERE / 'quality-003/source-after.json').read_bytes())
assert sha256(before).hexdigest() == expected[name]
start = before.index(b'fn fixed_slot_zero_nonzero_zero_removes_slot_focus_and_owned_portal()')
end = before.index(b'\n#[test]', start)
segment = before[start:end]
old = b'    let build = |angle| {\n        let count = Rc::clone(&mounts);\n        fixed_slot(\n            &global_spec(angle).expect("image").with_fullscreen(true),'
new = b'    let build = |angle| -> Result<Element, Box<dyn Error>> {\n        let count = Rc::clone(&mounts);\n        Ok(fixed_slot(\n            &global_spec(angle)?.with_fullscreen(true),'
assert segment.count(old) == 1
segment = segment.replace(old, new)
old_end = b'                .on_mount(move |_| count.set(count.get() + 1)),\n        )\n    };'
new_end = b'                .on_mount(move |_| count.set(count.get() + 1)),\n        ))\n    };'
assert segment.count(old_end) == 1
segment = segment.replace(old_end, new_end)
assert segment.count(b'build(0.0))?') == 2 and segment.count(b'build(19.0))?') == 1
segment = segment.replace(b'build(0.0))?', b'build(0.0)?)?').replace(b'build(19.0))?', b'build(19.0)?)?')
after = before[:start] + segment + before[end:]
for label, raw in [('before', before), ('after', after)]:
    artifact = OUT / label / name
    artifact.parent.mkdir(parents=True, exist_ok=True)
    artifact.write_bytes(raw)
(OUT / 'root-fix.patch').write_text(''.join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True),
                                                              fromfile='before/' + name, tofile='after/' + name)),
                                   encoding='utf-8', newline='\n')
path.write_bytes(after)
record = {'path': name, 'before_sha256': sha256(before).hexdigest(), 'after_sha256': sha256(after).hexdigest(),
          'change': 'propagate the same image fixture error from the closure; preserve all assertions and input cases',
          'clippy_failure_raw_sha256': sha256((HERE / 'quality-003/clippy.raw').read_bytes()).hexdigest()}
(OUT / 'record.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
print(json.dumps(record), flush=True)
