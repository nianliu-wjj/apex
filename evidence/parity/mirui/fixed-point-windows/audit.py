"""Offline audit of the frozen Q24.8 stage and its actual Git source identities."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

SHA = lambda data: sha256(data).hexdigest()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path, default=Path('evidence/parity/mirui/fixed-point-windows'))
    parser.add_argument('--storage', choices=('worktree', 'index', 'head'), default='worktree')
    parser.add_argument('--revision', default='HEAD')
    parser.add_argument('--expected-manifest-sha', required=True)
    args = parser.parse_args()
    root = Path(subprocess.check_output(['git', 'rev-parse', '--show-toplevel'], text=True).strip()).resolve()
    archive = args.archive.resolve()
    prefix = archive.relative_to(root).as_posix()
    records = []

    def check(label, passed, **extra):
        records.append({'check': label, 'passed': bool(passed), **extra})
        if not passed:
            raise ValueError(label)

    def read_root(name):
        if args.storage == 'worktree':
            return (root / name).read_bytes()
        revision = ':' + name if args.storage == 'index' else args.revision + ':' + name
        return subprocess.check_output(['git', 'show', revision], stderr=subprocess.PIPE)

    def read(name):
        return read_root(prefix + '/' + name)

    def members():
        if args.storage == 'worktree':
            return {p.relative_to(archive).as_posix() for p in archive.rglob('*') if p.is_file()}
        command = ['git', 'ls-files', '--cached', '--', prefix] if args.storage == 'index' else [
            'git', 'ls-tree', '-r', '--name-only', args.revision, '--', prefix]
        names = subprocess.check_output(command, text=True).splitlines()
        return {name[len(prefix) + 1:] for name in names}

    manifest_raw = read('artifact-manifest.json')
    check('externally pinned artifact manifest', SHA(manifest_raw) == args.expected_manifest_sha)
    manifest = json.loads(manifest_raw)
    listed = {row['path'] for row in manifest['members']}
    check('unique exact archive member set', len(listed) == len(manifest['members'])
          and members() == listed | {'artifact-manifest.json', 'archive-seal.json'})
    for row in manifest['members']:
        raw = read(row['path'])
        check('artifact: ' + row['path'], len(raw) == row['bytes'] and SHA(raw) == row['sha256'])
    seal = json.loads(read('archive-seal.json'))
    check('manifest seal', seal['manifest_sha256'] == SHA(manifest_raw))
    for row in manifest['inputs']:
        original_raw = read(row['prefix'] + '/artifact-manifest.json')
        check('original manifest: ' + row['prefix'], SHA(original_raw) == row['manifest_sha256'])
        original = json.loads(original_raw)['files']
        check('original exact member set: ' + row['prefix'],
              {p[len(row['prefix']) + 1:] for p in listed if p.startswith(row['prefix'] + '/')}
              == {r['path'] for r in original} | {'artifact-manifest.json'})
        check('original declared count: ' + row['prefix'], len(original) == row['count'])
        for item in original:
            raw = read(row['prefix'] + '/' + item['path'])
            check('original raw/LF: ' + row['prefix'] + '/' + item['path'],
                  len(raw) == item['bytes_raw'] and SHA(raw) == item['sha256_raw']
                  and SHA(raw.replace(b'\r\n', b'\n')) == item['sha256_lf'])
    historical = 'history/first-audit/'
    prior_raw = read(historical + 'artifact-manifest.json')
    check('prior failed audit manifest preserved', SHA(prior_raw)
          == '514242120d6ae8685eb0743b1b73a40c56e59ad98eb8a39f5e11a7a7737c8a3a')
    prior = json.loads(prior_raw)
    check('prior candidate reconstructed member count', len(prior['members']) + 2 == 114)
    for row in prior['members']:
        raw = read(historical + row['path'] if row['path'] in ('audit.py', 'README.md') else row['path'])
        check('prior candidate identity: ' + row['path'], len(raw) == row['bytes']
              and SHA(raw) == row['sha256'])
    prior_command = json.loads(read(historical + 'actual-run/command.json'))
    prior_stdout = read(historical + 'actual-run/stdout.raw')
    prior_stderr = read(historical + 'actual-run/stderr.raw')
    check('actual first auditor syntax failure retained', prior_command['exit_code'] == 1
          and SHA(prior_stdout) == prior_command['stdout_sha256']
          and SHA(prior_stderr) == prior_command['stderr_sha256']
          and b'SyntaxError' in prior_stderr)
    attempts = 'root-attempts/focused-002/'
    before = json.loads(read(attempts + 'source-before.json'))
    after = json.loads(read(attempts + 'source-after.json'))
    check('complete observed source guard unchanged', before == after, source_count=len(before))
    commands = json.loads(read(attempts + 'checks.json'))
    expected = {'format': 0, 'core-debug': 0, 'core-release-fixed': 0,
                'core-docs': 0, 'core-clippy': 0, 'components-grid-dock': 101}
    check('all actual attempt commands retained', {r['name']: r['exit_code'] for r in commands} == expected)
    for row in commands:
        raw = read(attempts + row['name'] + '.raw')
        check('actual raw result: ' + row['name'], len(raw) == row['raw_bytes']
              and SHA(raw) == row['raw_sha256'] and row['source_unchanged'])
    for name in ('core-debug', 'core-release-fixed'):
        raw = read(attempts + name + '.raw').decode('utf-8')
        check('actual nine enabled fixed tests: ' + name, '9 passed; 0 failed; 0 ignored' in raw)
    docs = read(attempts + 'core-docs.raw').decode('utf-8')
    check('actual private representation compile-fail doctest',
          'compile fail' in docs and '1 passed; 0 failed' in docs)
    initial = json.loads(read('root-attempts/focused-001/checks.json'))
    check('prior actual formatting failure retained', len(initial) == 1
          and initial[0]['name'] == 'format' and initial[0]['exit_code'] == 1)
    source_rows = json.loads(read('source-map.json'))
    check('exact four owned source paths', {r['path'] for r in source_rows} == {
        'crates/apex-core/src/lib.rs', 'crates/apex-core/src/geometry.rs',
        'crates/apex-core/src/fixed.rs', 'crates/apex-core/tests/fixed_point.rs'})
    source_details = []
    for row in source_rows:
        frozen = read(row['artifact'])
        current = read_root(row['path'])
        check('frozen observed production: ' + row['path'], SHA(frozen) == row['raw_sha256']
              and before[row['path']] == row['raw_sha256'])
        check('actual Git/worktree LF source: ' + row['path'],
              SHA(current.replace(b'\r\n', b'\n')) == row['lf_sha256'])
        source_details.append({'path': row['path'], 'raw_equal': current == frozen, 'lf_equal': True})
    report = {'passed': True, 'storage': args.storage,
              'revision': subprocess.check_output(['git', 'rev-parse', args.revision], text=True).strip()
              if args.storage == 'head' else None,
              'archive': prefix, 'manifest_sha256': SHA(manifest_raw), 'artifact_count': len(members()),
              'checks': records, 'source_details': source_details,
              'acceptance': 'Q24.8 core stage only; no complete MirUI/framework/ecosystem/native/FPS acceptance.'}
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return 0

if __name__ == '__main__':
    try:
        raise SystemExit(main())
    except (ValueError, OSError, KeyError, subprocess.CalledProcessError) as exc:
        print(json.dumps({'passed': False, 'error': str(exc)}, ensure_ascii=False), file=sys.stderr)
        raise SystemExit(1)
