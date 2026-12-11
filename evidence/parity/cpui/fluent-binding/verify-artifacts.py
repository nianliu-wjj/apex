"""Read-only archive verifier; never refresh snapshots or launch Cargo/native probes."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]

def sha(data):
    return hashlib.sha256(data).hexdigest()

def verify(git_ref=None, production=False):
    manifest_bytes = (HERE / 'manifest.json').read_bytes()
    manifest = json.loads(manifest_bytes)
    paths = [row['path'] for row in manifest['artifacts']]
    actual = sorted(path.relative_to(HERE).as_posix() for path in HERE.rglob('*')
                    if path.is_file() and path.name != 'manifest.json')
    assert paths == actual and len(paths) == len(set(paths)), 'Incomplete or duplicate artifact manifest'
    if git_ref is not None:
        name = (HERE / 'manifest.json').relative_to(ROOT).as_posix()
        ref = ':' + name if git_ref == 'index' else 'HEAD:' + name
        assert subprocess.check_output(['git', 'show', ref], cwd=ROOT) == manifest_bytes, 'Git-stored manifest bytes differ'
    for row in manifest['artifacts']:
        relative = Path(row['path'])
        assert not relative.is_absolute() and '..' not in relative.parts, row
        data = (HERE / relative).read_bytes()
        assert len(data) == row['bytes'] and sha(data) == row['sha256'], row['path']
        if git_ref is not None:
            name = str((HERE / relative).relative_to(ROOT)).replace('\\', '/')
            ref = ':' + name if git_ref == 'index' else 'HEAD:' + name
            stored = subprocess.check_output(['git', 'show', ref], cwd=ROOT)
            assert stored == data, f'Git-stored bytes differ: {name}'
    verification = json.loads((HERE / 'verification.json').read_bytes())
    final = verification['check_rounds'][-1]
    assert final['round'] == 'round-003' and final['test_totals'] == {'passed': 103, 'failed': 0, 'ignored': 1}
    assert final['test_binaries'] == 41
    for round_ in verification['check_rounds']:
        folder = HERE / 'checks' / round_['round']
        before = (folder / 'source-before.json').read_bytes()
        assert before == (folder / 'source-after.json').read_bytes()
        assert sha(before) == round_['source_snapshot_sha256'] and len(json.loads(before)) == round_['source_files']
        records = json.loads((folder / 'checks.json').read_bytes())
        assert records == round_['commands']
        for record in records:
            assert sha((folder / (record['name'] + '.txt')).read_bytes()) == record['raw_sha256'] and record['source_unchanged']
        results = re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',
                             (folder / 'app-tests.txt').read_text(encoding='utf-8'))
        assert len(results) == round_['test_binaries']
        totals = dict(zip(('passed', 'failed', 'ignored'),
                          (sum(int(row[index]) for row in results) for index in range(3))))
        assert totals == round_['test_totals']
        exits = [record['exit_code'] for record in records]
        assert exits == ([0, 101] if round_['round'] == 'round-001' else [0, 0, 0, 0])
    snapshot = (HERE / 'binaries/final/source.json').read_bytes()
    assert sha(snapshot) == verification['source_snapshot_sha256'] and len(json.loads(snapshot)) == 670
    assert snapshot == (HERE / 'checks/round-003/source-before.json').read_bytes()
    for row in verification['current_owned_six_sources']:
        archived = (HERE / 'source/final' / row['path']).read_bytes()
        assert sha(archived) == row['raw_sha256'] and sha(archived.replace(b'\r\n', b'\n')) == row['lf_sha256']
        assert json.loads(snapshot)[row['path']] == row['raw_sha256']
        if production:
            assert (ROOT / row['path']).read_bytes() == archived, f'Current owned production changed: {row["path"]}'
    for native in verification['native_rounds']:
        folder = HERE / 'checks' / native['round']
        summary = json.loads((folder / 'summary.json').read_bytes())
        assert summary['binary_sha256'] == native['binary_sha256'] and summary['passed'] == native['passed']
        assert len(summary['records']) == 4
        for row, expected in zip(summary['records'], native['records']):
            record = json.loads((folder / expected['folder'] / 'result.json').read_bytes())
            assert row == record and row['exit_code'] == expected['exit_code'] and row['passed'] == expected['passed']
            assert len(row['visible_owned_window_samples']) == expected['visible_samples']
            stdout = (folder / expected['folder'] / 'stdout.txt').read_text(encoding='utf-8')
            if row['passed']:
                assert 'PASS tracked-message worker-locale worker-replacement' in stdout
                presentations = re.findall(r'present phase=(\d+) label="([^"]*)" frames=(\d+) backend=(\w+) gpu=(\d+)', stdout)
                assert presentations and presentations[-1][1] == 'Updated Français'
            assert row['binary_sha256'] == native['binary_sha256']
            if row['passed']:
                parsed = [{'phase': int(phase), 'label': label, 'frames': int(frames),
                           'backend': backend, 'gpu': int(gpu)}
                          for phase, label, frames, backend, gpu in presentations]
                assert parsed == expected['presented']
                assert row['exit_code'] == 0 and row['timed_out'] is False
    assert verification['native_rounds'][0]['passed'] is False
    assert [row['exit_code'] for row in verification['native_rounds'][0]['records']] == [0, 1, 0, 1]
    final_native = verification['native_rounds'][-1]
    assert final_native['round'] == 'native-002' and final_native['passed'] is True
    assert [record['visible_samples'] for record in final_native['records']] == [82, 54, 26, 25]
    initial_patch = (HERE / 'proposal/initial.patch').read_bytes()
    assert len(initial_patch) == 35767 and sha(initial_patch) == '815f7a1c691ced346ad924503ea62311202991ff4168d68d6646cfc1f9fed132'
    final_patch = (HERE / 'proposal/final.patch').read_bytes()
    assert len(final_patch) == verification['final_patch']['bytes'] and sha(final_patch) == verification['final_patch']['sha256']
    print(json.dumps({'verified_artifacts': len(manifest['artifacts']), 'raw_failure_records_preserved': True,
                      'final_app_passed': 103, 'ignored': 1, 'test_binaries': 41,
                      'native_final_modes_passed': 4, 'owned_production_checked': production,
                      'git_stored_checked': git_ref, 'historical_global_snapshot_refreshed': False,
                      'cargo_or_native_started': False, 'full_goal_consecutive_passes': 0}))

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--git-index', action='store_true')
    group.add_argument('--git-head', action='store_true')
    parser.add_argument('--production', action='store_true', help='Check only the six owned current files; historical default does not depend on later production changes')
    arguments = parser.parse_args()
    verify('index' if arguments.git_index else 'head' if arguments.git_head else None, arguments.production)
