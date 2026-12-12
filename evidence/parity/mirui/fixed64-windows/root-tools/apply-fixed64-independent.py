from hashlib import sha256
import json
from pathlib import Path
import subprocess

ROOT = Path.cwd().resolve()
PROPOSAL = ROOT / 'target/reference/mirui-fixed64-independent-review'
OUT = Path(__file__).resolve().parent / 'fixed64-independent-001'
OUT.mkdir(exist_ok=False)
name = 'crates/apex-core/tests/fixed64_independent.rs'
assert not (ROOT / name).exists()
patch = PROPOSAL / 'fixed64-independent-tests.patch'
raw = patch.read_bytes()
assert len(raw) == 5005 and sha256(raw).hexdigest() == 'd9054356fecc7753f3de86d265ced100991b73bf9085532ecd88ab75b49eafcb'
assert raw.replace(b'\r\n', b'\n').count(b'+++ b/') == 1
assert b'+++ b/crates/apex-core/tests/fixed64_independent.rs\n' in raw.replace(b'\r\n', b'\n')
commands = []
for label, args in [('apply-check', ['git', 'apply', '--check', '--whitespace=nowarn', str(patch)]),
                    ('apply', ['git', 'apply', '--whitespace=nowarn', str(patch)])]:
    with (OUT / (label + '.raw')).open('xb') as stream:
        result = subprocess.run(args, stdout=stream, stderr=subprocess.STDOUT)
    commands.append({'name': label, 'command': args, 'exit_code': result.returncode})
    assert result.returncode == 0
after = (ROOT / name).read_bytes()
expected = (PROPOSAL / 'candidate' / name).read_bytes()
assert after.replace(b'\r\n', b'\n') == expected.replace(b'\r\n', b'\n')
assert after.count(b'#[test]') == 4
dest = OUT / 'after' / name
dest.parent.mkdir(parents=True)
dest.write_bytes(after)
report = {'path': name, 'patch_sha256': sha256(raw).hexdigest(), 'commands': commands,
          'source_sha256': sha256(after).hexdigest(), 'tests_authored': 4,
          'actual_rust_execution': 'pending; mathematical certificates are not actual Rust runs'}
(OUT / 'apply.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
print(json.dumps(report), flush=True)
