"""Read retained source, build, CSV and process records; never recollect native evidence."""
import argparse
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PREFIX = HERE.relative_to(ROOT).as_posix()

def git(*args):
    result = subprocess.run(['git', *args], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        raise ValueError(result.stderr.decode(errors='replace'))
    return result.stdout

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--storage', choices=('worktree', 'index', 'head'), default='worktree')
    parser.add_argument('--source', choices=('worktree', 'index', 'head'), default='worktree')
    args = parser.parse_args()
    checks = []
    def check(name, value):
        checks.append((name, bool(value)))
    def read(path, storage):
        parsed = PurePosixPath(path)
        if parsed.is_absolute() or '..' in parsed.parts or '\\' in path:
            raise ValueError('unsafe path: ' + path)
        return (ROOT / path).read_bytes() if storage == 'worktree' else git('show', (':' if storage == 'index' else 'HEAD:') + path)
    def archive(path):
        return read(PREFIX + '/' + path, args.storage)
    def obj(path):
        return json.loads(archive(path))
    try:
        raw = archive('manifest.json')
        manifest = json.loads(raw)
        check('manifest identity', archive('manifest.sha256').decode().split() == [sha256(raw).hexdigest(), 'manifest.json'])
        rows = manifest['artifacts']
        expected = {row['path'] for row in rows} | {'manifest.json', 'manifest.sha256'}
        if args.storage == 'worktree':
            actual = {path.relative_to(HERE).as_posix() for path in HERE.rglob('*') if path.is_file() and '__pycache__' not in path.parts}
        else:
            listing = git('ls-files', '--cached', '-z', '--', PREFIX) if args.storage == 'index' else git('ls-tree', '-r', '--name-only', '-z', 'HEAD', '--', PREFIX)
            actual = {row.decode()[len(PREFIX) + 1:] for row in listing.split(b'\0') if row}
        check('exact unique inventory', actual == expected and len(expected) == len(rows) + 2)
        check('count and bytes metadata', manifest['artifact_count'] == len(rows) and manifest['artifact_bytes'] == sum(row['bytes'] for row in rows))
        check('EXE not archived', not any(path.lower().endswith('.exe') for path in expected))
        for row in rows:
            data = archive(row['path'])
            check('artifact ' + row['path'], len(data) == row['bytes'] and sha256(data).hexdigest() == row['sha256'])
        source = obj('source-manifest.json')['files']
        check('three capture paths', len(source) == 3)
        for row in source:
            path = row['path']
            raw = archive('source/raw/' + path)
            normalized = archive('source/lf/' + path)
            check('raw source ' + path, len(raw) == row['raw_bytes'] and sha256(raw).hexdigest() == row['raw_sha256'])
            check('LF source ' + path, raw.replace(b'\r\n', b'\n') == normalized and len(normalized) == row['lf_bytes'] and sha256(normalized).hexdigest() == row['lf_sha256'])
            check('owned current LF source ' + path, read(path, args.source).replace(b'\r\n', b'\n') == normalized)
        app_source = read('src/app.rs', args.source).decode().replace('\r\n', '\n')
        start = app_source.index('    fn budget_met(')
        end = app_source.index('\n}\n', start)
        check('strict budget method retained', sha256(app_source[start:end].encode()).hexdigest() == '60ecec9af18e9dad7534d923c8b1cbb898b1d313e93a1dec439169f08c0c6b2d')
        before = obj('frozen-build/source-before.json')
        after = obj('frozen-build/source-after.json')
        build = obj('frozen-build/build-identity.json')
        check('historical 674 source paths stable', before == after and len(after) == 674 == build['source_count'] and build['source_unchanged'])
        check('original build zero and raw hash', build['exit_code'] == 0 and sha256(archive('frozen-build/build.txt')).hexdigest() == build['build_sha256'])
        expected_binary = {'bytes': 14076928, 'sha256': 'ad5200b360613d194b589c1ddae4bf38eb5442cb7edf74e79998cd3a8126e320'}
        check('historical release binary metadata', all(build['binary'][key] == value for key, value in expected_binary.items()))
        for number in (1, 2):
            prefix = f'regression/round-{number:03d}/'
            records = obj(prefix + 'checks.json')
            snapshot = obj(prefix + 'source-after.json')
            check(f'regression {number} 674 stable paths', obj(prefix + 'source-before.json') == snapshot and len(snapshot) == 674)
            check(f'regression {number} actual exits', [row['exit_code'] for row in records] == ([101] if number == 1 else [0, 0, 0, 0]))
            for row in records:
                check(prefix + row['name'] + ' raw', sha256(archive(prefix + row['name'] + '.txt')).hexdigest() == row['raw_sha256'] and row['source_unchanged'])
            if number == 2:
                check('successful regression equals frozen build', snapshot == after)
        summaries = {}
        for group in ('original-vsync', 'retry-vsync', 'retry-no-vsync'):
            prefix = 'native/' + group + '/'
            summary = obj(prefix + 'summary.json')
            summaries[group] = summary
            check(group + ' two actual backends', len(summary['results']) == 2 and {row['backend'] for row in summary['results']} == {'gpu', 'software'})
            check(group + ' aggregate remains incomplete/unpassed', not summary['collection_complete'] and not summary['workbench_all_internal_passed'] and summary['physical_display_acceptance'] is None and summary['overall_acceptance'] is None)
            for row in summary['results']:
                backend = row['backend']
                result = obj(prefix + backend + '/final-result.json')
                check(group + '/' + backend + ' result matches aggregate', result == row)
                check(group + '/' + backend + ' stable historical EXE', row['binary_before'] == row['binary_after'] == expected_binary and row['source_binary_unchanged'])
                for name, identity in row['artifacts'].items():
                    raw = archive(prefix + backend + '/' + name)
                    check(group + '/' + backend + ' raw result ' + name, len(raw) == identity['bytes'] and sha256(raw).hexdigest() == identity['sha256'])
        valid = [row for value in summaries.values() for row in value['results'] if row['collection_complete']]
        check('only one valid native capture, software unpassed', len(valid) == 1 and valid[0]['backend'] == 'software' and valid[0]['workbench_internal_pass'] is False and valid[0]['whole60_streak_matches_runtime'])
        check('software valid exposure', valid[0]['legacy_cadence_sample']['occluded_checks'] == 0 and valid[0]['legacy_cadence_sample']['expose_checks'] == 124)
        check('valid software strict streak failure', valid[0]['legacy_cadence_sample']['max_consecutive_late_intervals'] == 23 and valid[0]['csv_budget_subset']['no_two_consecutive_over_budget'] is False)
        analyzer = {'__name__': 'retained_readonly_analyzer'}
        exec(compile(archive('collector-support/scripts/analyze-benchmark-frames.py'), 'retained_analyzer', 'exec'), analyzer)
        diagnostic = obj('diagnostic-review/checks.json')
        csv_paths = {
            'original-software': 'native/original-vsync/software/frames.csv',
            'retry-gpu': 'native/retry-vsync/gpu/frames.csv',
            'retry-software': 'native/retry-vsync/software/frames.csv',
        }
        check('three whole60 CSV diagnostics', len(diagnostic) == 3)
        for row in diagnostic:
            name = row['name']
            raw = archive(csv_paths[name])
            stdout = archive('diagnostic-review/' + name + '.stdout.json')
            stderr = archive('diagnostic-review/' + name + '.stderr.txt')
            check(name + ' read-only raw identities', row['exit_code'] == 0 and sha256(raw).hexdigest() == row['csv_sha256'] and sha256(stdout).hexdigest() == row['stdout_sha256'] and sha256(stderr).hexdigest() == row['stderr_sha256'])
            metadata, frames = analyzer['parse'](raw.decode(), 120)
            computed = analyzer['analyze'](metadata, frames)
            check(name + ' recomputed complete CSV diagnostic', computed == json.loads(stdout) and row['performance_passed'] is False and row['exposure_valid'] is (name == 'retry-software'))
        for backend, size in (('gpu', [3673, 2569]), ('software', [1080, 740])):
            prefix = 'native/retry-no-vsync/' + backend + '/'
            process = obj(prefix + 'process.json')
            samples = obj(prefix + 'window-samples.json')
            check(backend + ' no-vsync actual resize, collector cleanup', samples[-1]['client_px'] == size and samples[-1]['native_state']['dpi'] == 144 and samples[-1]['status'] == 'actual_client_or_dpi_changed' and process['collector_killed'] and process['cleanup_before_poll'] is None)
        confirmations = obj('user-confirmations.json')
        check('user adjustment report kept separate from inference', confirmations['window_resize_reply'] == '有人或程序调整过窗口' and confirmations['no_vsync_external_adjustment_reported_by_user'] and confirmations['gpu_original_failure_cause'] is None)
        summary = obj('summary.json')
        check('six attempts, one valid, zero passed', (summary['attempts'], summary['exposure_and_whole60_valid_attempts'], summary['performance_passed_attempts']) == (6, 1, 0))
        check('no final acceptance or goal passes', summary['whole_goal_passes'] == 0 and all(summary[key] is False for key in ('release_size_acceptance', 'physical_display_acceptance', 'overall_acceptance')))
        failures = [name for name, value in checks if not value]
    except (OSError, ValueError, KeyError, TypeError) as error:
        failures = ['verification error: ' + str(error)]
    print(json.dumps({'storage': args.storage, 'source': args.source, 'checks': len(checks), 'failures': failures, 'whole_goal_passes': 0}, ensure_ascii=False, indent=2))
    return int(bool(failures))

if __name__ == '__main__':
    raise SystemExit(main())
