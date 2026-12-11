"""Read existing records and source only; never build or run Windows probes."""
import argparse
import difflib
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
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
        artifacts = manifest['artifacts']
        expected = {row['path'] for row in artifacts} | {'manifest.json', 'manifest.sha256'}
        if args.storage == 'worktree':
            actual = {path.relative_to(HERE).as_posix() for path in HERE.rglob('*') if path.is_file() and '__pycache__' not in path.parts}
        else:
            rows = git('ls-files', '--cached', '-z', '--', PREFIX) if args.storage == 'index' else git('ls-tree', '-r', '--name-only', '-z', 'HEAD', '--', PREFIX)
            actual = {row.decode()[len(PREFIX) + 1:] for row in rows.split(b'\0') if row}
        check('exact unique inventory', expected == actual and len(expected) == len(artifacts) + 2)
        check('metadata count/bytes', manifest['artifact_count'] == len(artifacts) and manifest['artifact_bytes'] == sum(row['bytes'] for row in artifacts))
        check('no executable archive', not any(path.lower().endswith('.exe') for path in expected))
        for row in artifacts:
            data = archive(row['path'])
            check('artifact ' + row['path'], len(data) == row['bytes'] and sha256(data).hexdigest() == row['sha256'])
        source = obj('source-manifest.json')['files']
        check('two owned paths', {row['path'] for row in source} == {'crates/apex-app/Cargo.toml', 'crates/apex-app/examples/fluent_multi_view.rs'})
        patch = []
        for row in source:
            path = row['path']
            raw = archive('source/raw/' + path)
            normalized = archive('source/lf/' + path)
            check('raw source ' + path, len(raw) == row['raw_bytes'] and sha256(raw).hexdigest() == row['raw_sha256'])
            check('LF source ' + path, raw.replace(b'\r\n', b'\n') == normalized and len(normalized) == row['lf_bytes'] and sha256(normalized).hexdigest() == row['lf_sha256'])
            check('actual production ' + path, read(path, args.source).replace(b'\r\n', b'\n') == normalized)
            old = archive('original-proposal/base/' + path).replace(b'\r\n', b'\n') if path.endswith('Cargo.toml') else b''
            patch.append(f'diff --git a/{path} b/{path}\n')
            if not old:
                patch.append('new file mode 100644\n')
            patch.extend(difflib.unified_diff(old.decode().splitlines(keepends=True), normalized.decode().splitlines(keepends=True),
                fromfile='a/' + path if old else '/dev/null', tofile='b/' + path))
        check('final patch rebuilt from baseline', archive('final.patch') == ''.join(patch).encode())
        reverse = obj('patch-validation/check.json')
        check('reverse check zero', reverse['exit_code'] == 0 and '--check' in reverse['command'] and '--reverse' in reverse['command'])
        for stream in ('stdout', 'stderr'):
            check('reverse raw ' + stream, sha256(archive('patch-validation/' + stream + '.txt')).hexdigest() == reverse[stream + '_sha256'])
        final_source = None
        for number in (1, 2):
            prefix = f'raw/round-{number:03d}/'
            before, after = obj(prefix + 'source-before.json'), obj(prefix + 'source-after.json')
            records = obj(prefix + 'checks.json')
            check(f'round {number} 675 stable paths', before == after and len(after) == 675)
            check(f'round {number} four commands zero', len(records) == 4 and all(row['exit_code'] == 0 and row['source_unchanged'] for row in records))
            for row in records:
                check(prefix + row['name'] + ' raw', sha256(archive(prefix + row['name'] + '.txt')).hexdigest() == row['raw_sha256'])
            frozen = f'frozen/attempt-{number:03d}/'
            binary = obj(frozen + 'binary.json')
            check(f'round {number} frozen source', obj(frozen + 'source.json') == after and binary['source_file_count'] == 675 and sha256(archive(frozen + 'source.json')).hexdigest() == binary['source_snapshot_sha256'])
            check(f'round {number} built binary metadata', binary['bytes'] == 18078208 and binary['build_exit_code'] == 0 and binary['release_size_acceptance'] is False)
            check(f'round {number} Win32 helper identity', binary['win32_helper_sha256'] == sha256(archive('collector-support/scripts/check-native-view-windows.py')).hexdigest())
            if number == 2:
                final_source = after
                check('final frozen binary SHA', binary['sha256'] == '8218010bb9ee1f0234ac9f560fe5abbfa9201a0125b3ac6c85b27333865ed366')
        for row in source:
            check('owned tested source ' + row['path'], final_source[row['path']] == row['raw_sha256'])
        rows = [tuple(map(int, row)) for row in re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored', archive('raw/round-002/app-tests.txt').decode())]
        summary = obj('summary.json')
        totals = (len(rows), sum(row[0] for row in rows), sum(row[1] for row in rows), sum(row[2] for row in rows))
        check('42 programs / 103 passed / 1 existing ignored', totals == (42, 103, 0, 1) == tuple(summary[key] for key in ('test_programs', 'passed', 'failed', 'ignored')))
        check('whole goal remains zero / no performance or pixels', summary['whole_goal_passes'] == 0 and all(summary[key] is False for key in ('performance_acceptance', 'physical_scanout_verified', 'pixel_reference_verified')))
        for number in (1, 2):
            prefix = f'native/attempt-{number:03d}/'
            native = obj(prefix + 'summary.json')
            check(f'native {number} two backends', len(native['records']) == 2 and {row['backend_requested'] for row in native['records']} == {'gpu', 'software'})
            check(f'native {number} actual aggregate', native['passed'] is (number == 2) and all(native[key] is False for key in ('performance_acceptance', 'physical_scanout_verified', 'pixel_reference_verified')))
            for row in native['records']:
                backend = row['backend_requested']
                individual = obj(prefix + backend + '/result.json')
                check(prefix + backend + ' aggregate/raw', individual == row and row['binary_sha256'] == obj(f'frozen/attempt-{number:03d}/binary.json')['sha256'])
                stdout = archive(prefix + backend + '/stdout.txt').decode()
                stderr = archive(prefix + backend + '/stderr.txt').decode()
                if number == 1:
                    check(backend + ' first failure retained', row['exit_code'] == 1 and not row['passed'] and 'MissingTranslation' in stderr and 'race' in stderr)
                    continue
                check(backend + ' native exit zero', row['exit_code'] == 0 and row['passed'] and not row['timed_out'] and not stderr)
                simultaneous = row['distinct_simultaneous_hwnd_samples']
                remaining = row['second_only_after_both_samples']
                check(backend + ' actual two windows and remaining', bool(simultaneous) and bool(remaining) and all(item['pid'] == row['pid'] and item['first_hwnd'] != item['second_hwnd'] for item in simultaneous) and all(item['pid'] == row['pid'] and item['logical_id'] == 2 for item in remaining))
                expected_labels = {1: ['English', 'Français', 'Updated Français'], 2: ['English', 'Français', 'Updated Français', 'English', 'After-close English', 'After-close Français']}
                labels = {1: [], 2: []}
                for match in re.finditer(r'^present window=([12]) label=("(?:[^"\\]|\\.)*") revision=', stdout, re.MULTILINE):
                    key, label = int(match.group(1)), json.loads(match.group(2))
                    if not labels[key] or labels[key][-1] != label:
                        labels[key].append(label)
                check(backend + ' actual mounted label sequences', labels == expected_labels and {int(key): value for key, value in row['mounted_label_sequences_from_stdout'].items()} == labels)
                quiet = re.search(r'^idle200 revision=(\d+) callbacks_before=(\[[\d, ]+\]) callbacks_after=(\[[\d, ]+\])', stdout, re.MULTILINE)
                check(backend + ' actual quiet callback counts', quiet is not None and json.loads(quiet.group(2)) == json.loads(quiet.group(3)) and row['idle200_callback_counts_unchanged'])
                check(backend + ' real final assertion marker', 'PASS shared-fluent actual-two-windows registration-race same-revision idle-200ms local-first-close second-continues closed-weaks backend=' in stdout)
        failures = [name for name, value in checks if not value]
    except (OSError, ValueError, KeyError, TypeError) as error:
        failures = ['verification error: ' + str(error)]
    print(json.dumps({'storage': args.storage, 'source': args.source, 'checks': len(checks), 'failures': failures, 'whole_goal_passes': 0}, ensure_ascii=False, indent=2))
    return int(bool(failures))

if __name__ == '__main__':
    raise SystemExit(main())
