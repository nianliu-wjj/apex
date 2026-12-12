"""Summarize actual complete Cargo records without upgrading their acceptance scope."""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

assert len(sys.argv) == 2
folder = Path(__file__).resolve().parent / sys.argv[1]
assert folder.parent == Path(__file__).resolve().parent
before = json.loads((folder / 'source-before.json').read_bytes())
assert before == json.loads((folder / 'source-after.json').read_bytes())
checks = json.loads((folder / 'checks.json').read_bytes())
required = {'format', 'type-check', 'core-release-fixed', 'regression-tests', 'clippy',
            'documentation-tests', 'dock-native-build'}
assert len(checks) == len(required) and {row['name'] for row in checks} == required
summary = []
for row in checks:
    raw = (folder / (row['name'] + '.raw')).read_bytes()
    assert len(raw) == row['raw_bytes'] and sha256(raw).hexdigest() == row['raw_sha256']
    assert row['exit_code'] == 0 and row['source_unchanged'] is True and row['source_count'] == len(before)
    text = raw.decode('utf-8')
    programs = re.findall(r'^\s*(?:Running|Doc-tests)\s+(.+)$', text, re.M)
    tests = re.findall(r'^test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', text, re.M)
    totals = {name: sum(int(test[index]) for test in tests) for index, name in enumerate(('passed', 'failed', 'ignored'))}
    assert totals['failed'] == 0
    summary.append({'name': row['name'], 'exit_code': row['exit_code'], 'raw_sha256': row['raw_sha256'],
                    'test_programs': len(programs), 'result_lines': len(tests), **totals})
result = {'source_count': len(before), 'source_unchanged': True, 'checks': summary,
          'windows': True, 'native_ui_tested': False, 'complete_framework_acceptance': False,
          'complete_component_acceptance': False, 'performance_acceptance': False,
          'whole_scope_passes': '0/3'}
with (folder / 'summary.json').open('x', encoding='utf-8', newline='\n') as stream:
    stream.write(json.dumps(result, indent=2) + '\n')
print(json.dumps(result), flush=True)
