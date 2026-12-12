"""Read-only frozen Fixed64 archive and actual Git source identity audit."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from storage import ArchiveStorage, safe_relative_path

SHA = lambda data: sha256(data).hexdigest()

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path.cwd())
    parser.add_argument('--archive', type=Path, required=True)
    parser.add_argument('--storage', choices=('worktree', 'index', 'head'), default='worktree')
    parser.add_argument('--revision', default='HEAD')
    parser.add_argument('--expected-manifest-sha', required=True)
    args = parser.parse_args()
    assert __debug__
    reader = ArchiveStorage(args.root, args.archive, args.storage, args.revision)
    raw_manifest = reader.read('artifact-manifest.json')
    assert SHA(raw_manifest) == args.expected_manifest_sha
    manifest = json.loads(raw_manifest)
    rows = manifest['members']
    names = [row['path'] for row in rows]
    assert len(names) == len(set(names)) and all(safe_relative_path(name) for name in names)
    assert reader.members() == set(names) | {'artifact-manifest.json', 'archive-seal.json'}
    reader.preload([reader.prefix + '/' + name for name in names])
    checks = 2
    for row in rows:
        raw = reader.read(row['path'])
        assert len(raw) == row['bytes'] and SHA(raw) == row['sha256'], row['path']
        checks += 1
    seal = json.loads(reader.read('archive-seal.json'))
    assert seal['manifest_sha256'] == SHA(raw_manifest) and seal['artifact_count'] == len(rows) + 2
    assert seal['artifact_bytes_without_seal'] == sum(row['bytes'] for row in rows) + len(raw_manifest)
    checks += 2
    for original in manifest['inputs']:
        raw = reader.read(original['prefix'] + '/' + original['manifest'])
        assert SHA(raw) == original['sha256']
        entries = json.loads(raw)[original['members_key']]
        assert len(entries) == original['count']
        for row in entries:
            data = reader.read(original['prefix'] + '/' + row['path'])
            assert len(data) == row['bytes'] and SHA(data) == row['sha256']
            if 'lf_sha256' in row:
                assert SHA(data.replace(b'\r\n', b'\n')) == row['lf_sha256']
            checks += 1
    workspace = manifest['successful_verification']
    assert re.fullmatch(r'verification-[0-9]{3}', workspace)
    before = json.loads(reader.read('root-attempts/' + workspace + '/source-before.json'))
    assert before == json.loads(reader.read('root-attempts/' + workspace + '/source-after.json'))
    actual = json.loads(reader.read('root-attempts/' + workspace + '/checks.json'))
    required = {'format', 'type-check', 'targeted-components', 'targeted-scene', 'targeted-software',
                'targeted-editor', 'clippy', 'documentation-tests', 'dock-native-build'}
    assert len(actual) == len(required) and {row['name'] for row in actual} == required
    for row in actual:
        data = reader.read('root-attempts/' + workspace + '/' + row['name'] + '.raw')
        assert len(data) == row['raw_bytes'] and SHA(data) == row['raw_sha256']
        assert row['exit_code'] == 0 and row['source_unchanged'] is True and row['source_count'] == len(before)
        checks += 1
    old = json.loads(reader.read('root-attempts/workspace-002/source-before.json'))
    assert old == json.loads(reader.read('root-attempts/workspace-002/source-after.json'))
    dependency = json.loads(reader.read('core-dependency-identity.json'))
    expected = {name for name in before if name.startswith(('crates/apex-core/', 'crates/apex-macros/'))
                or name in ('Cargo.toml', 'Cargo.lock')}
    assert set(dependency) == expected and all(dependency[name] == before[name] == old[name] for name in dependency)
    previous = json.loads(reader.read('root-attempts/workspace-002/checks.json'))
    assert [(row['name'], row['exit_code']) for row in previous] == [
        ('format', 0), ('type-check', 0), ('core-release-fixed', 0), ('regression-tests', 0), ('clippy', 101)]
    for row in previous:
        data = reader.read('root-attempts/workspace-002/' + row['name'] + '.raw')
        assert len(data) == row['raw_bytes'] and SHA(data) == row['raw_sha256']
        assert row['source_unchanged'] is True and row['source_count'] == len(old)
        checks += 1
    sources = json.loads(reader.read('source-map.json'))
    assert len(sources) == 4 and len({row['path'] for row in sources}) == 4
    reader.preload([row['path'] for row in sources])
    source_results = []
    for row in sources:
        owned = reader.read(row['artifact'])
        assert SHA(owned) == row['raw_sha256'] == before[row['path']] == old[row['path']]
        assert SHA(owned.replace(b'\r\n', b'\n')) == row['lf_sha256']
        stored = reader.read_root(row['path'])
        assert SHA(stored.replace(b'\r\n', b'\n')) == row['lf_sha256'], row['path']
        source_results.append({'path': row['path'], 'raw_sha256': SHA(stored),
                               'raw_matches_frozen': SHA(stored) == row['raw_sha256'], 'lf_matches': True})
        checks += 3
    print(json.dumps({'exit_code': 0, 'storage': args.storage, 'revision': args.revision,
                      'resolved_tree_oid': reader.resolved_tree_oid, 'checks': checks,
                      'manifest_sha256': SHA(raw_manifest), 'artifacts': len(rows) + 2,
                      'source_count_observed_during_checks': len(before), 'owned_sources': source_results,
                      'whole_scope_acceptance': False, 'whole_scope_passes': '0/3'}), flush=True)

if __name__ == '__main__':
    main()
