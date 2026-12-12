from hashlib import sha256
import difflib
import json
from pathlib import Path
import subprocess
import sys
import tomllib

ROOT = Path.cwd().resolve()
assert len(sys.argv) == 2 and sys.argv[1] in ('compositing', 'fixed64')
kind = sys.argv[1]
PROPOSAL = ROOT / 'target/reference' / ('watermark-fixed-compositing-proposed' if kind == 'compositing' else 'mirui-fixed64-proposed')
OUT = Path(__file__).resolve().parent / (kind + '-001')
OUT.mkdir(exist_ok=False)
SHA = lambda value: sha256(value).hexdigest()
manifest_name = 'manifest.json' if kind == 'compositing' else 'artifact-manifest.json'
expected_sha = '62db0e7d7e75c900650f8aac2ce6ec095cdd941aa826119cdedd516ab48a809b' if kind == 'compositing' else 'a25dafb10d6eea961dfeaae3ff97aafb54f4d904db31ce27db790bc0d6976b1b'
manifest_raw = (PROPOSAL / manifest_name).read_bytes()
assert SHA(manifest_raw) == expected_sha
manifest = json.loads(manifest_raw)
members = manifest['members'] if kind == 'compositing' else manifest['artifacts']
expected = {row['path'] for row in members}
controls = {manifest_name, 'seal.json'} if kind == 'compositing' else {manifest_name}
assert {p.relative_to(PROPOSAL).as_posix() for p in PROPOSAL.rglob('*') if p.is_file()} == expected | controls
for row in members:
    raw = (PROPOSAL / row['path']).read_bytes()
    assert len(raw) == row['bytes'] and SHA(raw) == row['sha256'], row['path']
if kind == 'compositing':
    seal = json.loads((PROPOSAL / 'seal.json').read_bytes())
    assert seal['manifest_sha256'] == expected_sha
    for name, digest in seal['frozen_files'].items():
        assert SHA((PROPOSAL / name).read_bytes()) == digest
    owned = [row for row in json.loads((PROPOSAL / 'owned-sources.json').read_bytes()) if row['changed']]
    names = [row['path'] for row in owned]
    assert len(names) == 7 and set(names) == set(manifest['modified_paths'])
    patch_name = 'watermark-fixed-compositing.patch'
    patch_sha = 'f6c9eecce7845ea401b538660617219f0831cee66af28bdab060da36d3e6786b'
else:
    identity = json.loads((PROPOSAL / 'proposal-identity.json').read_bytes())
    for row in identity['apex_base_files']:
        raw = (ROOT / row['path']).read_bytes()
        assert SHA(raw.replace(b'\r\n', b'\n')) == row['lf_sha256'], row['path']
    names = identity['patch_paths']
    assert len(names) == 3
    for name in identity['new_production_paths_absent']:
        assert not (ROOT / name).exists(), name
    patch_name = 'apex-fixed64.patch'
    patch_sha = '8867f3afb056f6f399a40e6085d13c0008a817c679a61648713de5a13e1091b2'
before = {}
expected_after = {}
for name in names:
    path = ROOT / name
    raw = path.read_bytes() if path.exists() else b''
    before[name] = raw
    dest = OUT / 'before' / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(raw)
    candidate = (PROPOSAL / 'candidate' / name).read_bytes().replace(b'\r\n', b'\n')
    if kind == 'compositing':
        base = (PROPOSAL / 'base' / name).read_bytes().replace(b'\r\n', b'\n')
        if name == 'crates/apex-components/src/widgets/watermark/tests.rs':
            assert candidate.startswith(base) and raw.replace(b'\r\n', b'\n').count(b'#[test]') == 54
            assert SHA(raw) == 'bd2822c774090f842e4e5ee6e0183b68a985699487157c9e44cdf060bf22e253'
            candidate = raw.replace(b'\r\n', b'\n') + candidate[len(base):]
        else:
            assert raw.replace(b'\r\n', b'\n') == base, name
    expected_after[name] = candidate
verify_args = [sys.executable, '-B', '-X', 'utf8', str(PROPOSAL / ('verify.py' if kind == 'compositing' else 'verify-static.py'))]
if kind == 'compositing':
    verify_args.append('--self-test')
with (OUT / 'verify.raw').open('xb') as stream:
    verified = subprocess.run(verify_args, stdout=stream, stderr=subprocess.STDOUT)
assert verified.returncode == 0
patch = PROPOSAL / patch_name
assert SHA(patch.read_bytes()) == patch_sha
commands = []
for name, args in [('apply-check', ['git', 'apply', '--check', '--whitespace=nowarn', str(patch)]),
                   ('apply', ['git', 'apply', '--whitespace=nowarn', str(patch)])]:
    with (OUT / (name + '.raw')).open('xb') as stream:
        result = subprocess.run(args, stdout=stream, stderr=subprocess.STDOUT)
    commands.append({'name': name, 'command': args, 'exit_code': result.returncode})
    assert result.returncode == 0, name
records = []
for name in names:
    raw = (ROOT / name).read_bytes()
    assert raw.replace(b'\r\n', b'\n') == expected_after[name], name
    dest = OUT / 'after' / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(raw)
    records.append({'path': name, 'before_raw_sha256': SHA(before[name]), 'after_raw_sha256': SHA(raw),
                    'after_lf_sha256': SHA(raw.replace(b'\r\n', b'\n'))})
if kind == 'compositing':
    lock = ROOT / 'Cargo.lock'
    old = lock.read_bytes()
    text = old.decode().replace('\r\n', '\n')
    marker = '[[package]]\nname = "apex-components"\n'
    start = text.index(marker)
    end = text.index('\n[[package]]', start + len(marker))
    block = text[start:end]
    assert block.count(' "apex-scene",\n') == 1 and ' "apex-software",\n' not in block
    new = (text[:start] + block.replace(' "apex-scene",\n', ' "apex-scene",\n "apex-software",\n') + text[end:]).encode()
    old_data = tomllib.loads(old.decode())
    new_data = tomllib.loads(new.decode())
    old_components = next(p for p in old_data['package'] if p['name'] == 'apex-components')
    new_components = next(p for p in new_data['package'] if p['name'] == 'apex-components')
    assert new_components['dependencies'] == sorted(old_components['dependencies'] + ['apex-software'])
    old_components['dependencies'] = new_components['dependencies']
    assert old_data == new_data
    for label, raw in [('before', old), ('after', new)]:
        dest = OUT / label / 'Cargo.lock'
        dest.write_bytes(raw)
    lock.write_bytes(new)
    diff = ''.join(difflib.unified_diff(text.splitlines(True), new.decode().splitlines(True), fromfile='a/Cargo.lock', tofile='b/Cargo.lock'))
    (OUT / 'root-lock.patch').write_bytes(diff.encode())
    (OUT / 'root-lock.json').write_text(json.dumps({'before_sha256': SHA(old), 'after_sha256': SHA(new),
        'change': 'Only existing apex-software workspace dev-dependency edge for real component framebuffer tests.',
        'all_package_versions_and_other_metadata_unchanged': True, 'locked_cargo_validation': 'pending'}, indent=2) + '\n', encoding='utf-8')
report = {'kind': kind, 'proposal_manifest_sha256': expected_sha, 'artifact_count': len(members),
          'verify_exit_code': verified.returncode, 'patch_sha256': patch_sha, 'commands': commands,
          'sources': records, 'acceptance': 'Applied source only; actual Rust/native/performance verification pending.'}
(OUT / 'apply.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
print(json.dumps(report), flush=True)
