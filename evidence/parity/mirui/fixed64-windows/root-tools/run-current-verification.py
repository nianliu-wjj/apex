"""Verify the affected packages without repeating the previous complete regression."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
assert sys.platform == 'win32' and len(sys.argv) == 4
quality_name, build_name, output_name = sys.argv[1:]
assert re.fullmatch(r'quality-[0-9]{3}', quality_name) and re.fullmatch(r'verification-[0-9]{3}', output_name)
assert re.fullmatch(r'dock-build-retry-[0-9]{3}', build_name)
QUALITY = HERE / quality_name
BUILD = HERE / build_name
OUT = HERE / output_name

def sources():
    names = subprocess.check_output(['rg', '--files', 'crates', 'src'], text=True).splitlines()
    paths = {name.replace('\\', '/') for name in names if Path(name).suffix in ('.rs', '.toml', '.wgsl')}
    paths |= {'Cargo.toml', 'Cargo.lock', 'scripts/analyze-benchmark-stages.py'}
    return {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(paths)}

def save(name, value):
    with (OUT / name).open('x', encoding='utf-8', newline='\n') as stream:
        stream.write(json.dumps(value, indent=2) + '\n')

before = sources()
assert before == json.loads((QUALITY / 'source-before.json').read_bytes())
assert before == json.loads((QUALITY / 'source-after.json').read_bytes())
quality = json.loads((QUALITY / 'checks.json').read_bytes())
assert {row['name'] for row in quality} == {'format', 'clippy', 'documentation-tests', 'dock-native-build'} and len(quality) == 4
for row in quality:
    raw = (QUALITY / (row['name'] + '.raw')).read_bytes()
    assert row['exit_code'] == (101 if row['name'] == 'dock-native-build' else 0)
    assert row['source_unchanged'] is True and row['source_count'] == len(before)
    assert len(raw) == row['raw_bytes'] and sha256(raw).hexdigest() == row['raw_sha256']
quality = [row for row in quality if row['name'] != 'dock-native-build']
assert before == json.loads((BUILD / 'source-before.json').read_bytes())
assert before == json.loads((BUILD / 'source-after.json').read_bytes())
build = json.loads((BUILD / 'checks.json').read_bytes())
assert len(build) == 1 and build[0]['name'] == 'dock-native-build'
for row in build:
    raw = (BUILD / (row['name'] + '.raw')).read_bytes()
    assert row['exit_code'] == 0 and row['source_unchanged'] is True and row['source_count'] == len(before)
    assert len(raw) == row['raw_bytes'] and sha256(raw).hexdigest() == row['raw_sha256']
prior = HERE / 'workspace-002'
old = json.loads((prior / 'source-before.json').read_bytes())
assert old == json.loads((prior / 'source-after.json').read_bytes()) and old.keys() == before.keys()
changed = sorted(name for name in before if before[name] != old[name])
expected_delta = ['crates/apex-components/src/widgets/watermark.rs',
                  'crates/apex-components/src/widgets/watermark/tests.rs',
                  'crates/apex-editor/tests/large_text_edit.rs', 'crates/apex-scene/src/graph.rs']
assert changed == expected_delta
previous = json.loads((prior / 'checks.json').read_bytes())
assert [(row['name'], row['exit_code']) for row in previous] == [
    ('format', 0), ('type-check', 0), ('core-release-fixed', 0), ('regression-tests', 0), ('clippy', 101)]
for row in previous:
    raw = (prior / (row['name'] + '.raw')).read_bytes()
    assert len(raw) == row['raw_bytes'] and sha256(raw).hexdigest() == row['raw_sha256']
    assert row['source_unchanged'] is True and row['source_count'] == len(old)
OUT.mkdir(exist_ok=False)
save('source-before.json', before)
shutil.copytree(QUALITY, OUT / 'retained-quality')
shutil.copytree(BUILD, OUT / 'retained-build-retry')
shutil.copytree(prior, OUT / 'prior-workspace')
records = []
for row in quality:
    shutil.copyfile(QUALITY / (row['name'] + '.raw'), OUT / (row['name'] + '.raw'))
    records.append(row | {'record_origin': quality_name, 'reexecuted_here': False})
for row in build:
    shutil.copyfile(BUILD / (row['name'] + '.raw'), OUT / (row['name'] + '.raw'))
    records.append(row | {'record_origin': build_name, 'reexecuted_here': False})
save('imported-quality.json', records)
for name in ('scene-type-fix-001', 'watermark-loop-fix-001', 'watermark-loop-format-001',
             'watermark-test-result-fix-001', 'editor-test-error-fix-001', 'editor-test-error-format-001'):
    shutil.copytree(HERE / name, OUT / 'delta-attempts' / name)
results = re.findall(rb'^test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',
                     (prior / 'regression-tests.raw').read_bytes(), re.M)
save('regression-provenance.json', {
    'prior_full_workspace': 'prior-workspace', 'prior_source_count': len(old),
    'prior_test_result_programs': len(results),
    'prior_passed': sum(int(row[0]) for row in results), 'prior_failed': sum(int(row[1]) for row in results),
    'prior_ignored': sum(int(row[2]) for row in results),
    'current_source_delta': [{'path': name, 'prior_sha256': old[name], 'current_sha256': before[name]} for name in changed],
    'current_full_workspace_regression_repeated': False,
    'current_checks_scope': 'whole-workspace typecheck/clippy/doctests plus affected-package tests and debug Dock build',
    'whole_scope_acceptance': False})
base = ['--locked', '--offline', '-j1']
commands = [
    ('type-check', ['cargo', 'check', *base, '--workspace', '--all-targets', '--all-features']),
    ('targeted-components', ['cargo', 'test', *base, '-p', 'apex-components', '--all-features', '--lib', '--test', 'datagrid_windowed', '--test', 'dock_layout']),
    ('targeted-scene', ['cargo', 'test', *base, '-p', 'apex-scene', '--all-features', '--test', 'graph']),
    ('targeted-software', ['cargo', 'test', *base, '-p', 'apex-software', '--all-features', '--test', 'images']),
    ('targeted-editor', ['cargo', 'test', *base, '-p', 'apex-editor', '--all-features', '--test', 'large_text_edit']),
]
for name, command in commands:
    environment = os.environ.copy()
    environment['CARGO_INCREMENTAL'] = '0'
    with (OUT / (name + '.raw')).open('xb') as raw:
        process = subprocess.run(command, cwd=ROOT, env=environment, stdout=raw, stderr=subprocess.STDOUT)
    data = (OUT / (name + '.raw')).read_bytes()
    after = sources()
    (OUT / 'source-after.json').write_text(json.dumps(after, indent=2) + '\n', encoding='utf-8')
    record = {'name': name, 'command': command, 'exit_code': process.returncode,
              'source_unchanged': before == after, 'source_count': len(before),
              'raw_bytes': len(data), 'raw_sha256': sha256(data).hexdigest(),
              'record_origin': output_name, 'reexecuted_here': True,
              'environment_override': {'CARGO_INCREMENTAL': '0'}}
    records.append(record)
    (OUT / 'checks.json').write_text(json.dumps(records, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(record), flush=True)
    assert before == after
    if process.returncode:
        print(data.decode('utf-8', errors='replace')[-12000:], flush=True)
        raise SystemExit(process.returncode)
save('result.json', {'exit_code': 0, 'source_count': len(before), 'source_unchanged': True,
                    'actual_checks': len(records), 'current_full_workspace_regression_repeated': False,
                    'whole_scope_acceptance': False, 'whole_scope_passes': '0/3'})
print('PASS affected-package verification; previous complete regression remains historical, full scope remains unaccepted', flush=True)
