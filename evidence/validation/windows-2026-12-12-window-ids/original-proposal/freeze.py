"""Freeze only isolated window-ID candidates; never compile or change production."""
import difflib
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PREFIX = 'crates/apex-platform/src/'
PATHS = [PREFIX + name for name in [
    'multi_window.rs', 'dispatcher.rs', 'multi_window_tests.rs', 'window_ids_tests.rs',
]]
CHECKS = HERE / 'checks'
CHECKS.mkdir(exist_ok=True)

def sha(data): return hashlib.sha256(data).hexdigest()
def put_json(path, value): path.write_bytes((json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode())
def check(name, command):
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (CHECKS / (name + '.raw')).write_bytes(result.stdout)
    (CHECKS / (name + '.exit')).write_bytes((str(result.returncode) + '\n').encode())
    put_json(CHECKS / (name + '.json'), {
        'command': command, 'exit_code': result.returncode,
        'raw_sha256': sha(result.stdout), 'cargo_or_native_started': False,
    })
    if result.returncode:
        print(result.stdout.decode(errors='replace'), end='')
        raise SystemExit(result.returncode)

base = json.loads((HERE / 'base-identity.json').read_bytes())
for name, identity in base.items():
    assert sha((ROOT / name).read_bytes()) == identity['raw_sha256'], name
assert not (ROOT / PATHS[-1]).exists(), PATHS[-1]
files = [str(HERE / 'candidate' / name) for name in PATHS]
check('owned-format-run', ['rustfmt', '--edition', '2024', '--config', 'skip_children=true', *files])
check('owned-format-check', ['rustfmt', '--edition', '2024', '--check', '--config', 'skip_children=true', *files])

patch = ''
for name in PATHS:
    before, after = HERE / 'base' / name, HERE / 'candidate' / name
    old = before.read_bytes().replace(b'\r\n', b'\n').decode() if before.exists() else ''
    new = after.read_bytes().replace(b'\r\n', b'\n').decode()
    assert old != new, name
    patch += f'diff --git a/{name} b/{name}\n'
    if not before.exists(): patch += 'new file mode 100644\n'
    patch += ''.join(difflib.unified_diff(old.splitlines(keepends=True), new.splitlines(keepends=True),
        fromfile='a/' + name if before.exists() else '/dev/null', tofile='b/' + name))
(HERE / 'changes.patch').write_bytes(patch.encode())
check('apply-check', ['git', 'apply', '--check', '--whitespace=error', str(HERE / 'changes.patch')])
check('caller-search', ['rg', '-n', 'DispatchError::|MultiWindowControl::new|WindowSlotTracker|open_with_id',
                       'crates/apex-platform', 'crates/apex-runtime'])

winit = Path(os.environ['CARGO_HOME']) / 'registry/src/index.crates.io-1949cf8c6b5b557f/winit-0.30.13'
native = winit / 'src/platform_impl/windows/event_loop.rs'
source = native.read_bytes()
ref = HERE / 'reference-winit'
ref.mkdir(exist_ok=True)
selected = []
for first, last, name in [(237, 271, 'windows-receive-lines.txt'), (814, 840, 'windows-send-lines.txt')]:
    lines = source.splitlines(keepends=True)
    selected_bytes = b''.join(str(index + 1).encode() + b': ' + line for index, line in enumerate(lines)
                              if first <= index + 1 <= last)
    (ref / name).write_bytes(selected_bytes)
    selected.append({'path': name, 'first_source_line': first, 'last_source_line': last,
                     'bytes': len(selected_bytes), 'sha256': sha(selected_bytes)})
for name in ['LICENSE', 'Cargo.toml.orig']:
    data = (winit / name).read_bytes()
    (ref / name).write_bytes(data)
    selected.append({'path': name, 'bytes': len(data), 'sha256': sha(data)})
lock = (ROOT / 'Cargo.lock').read_bytes()
package = re.search(rb'\[\[package\]\]\s+name = "winit"\s+version = "([^"]+)"\s+source = "([^"]+)"\s+checksum = "([^"]+)"', lock)
assert package and package.group(1) == b'0.30.13'
put_json(ref / 'identity.json', {
    'source': 'Local Cargo registry source; no network/package download or official blob validation performed',
    'local_path': str(native), 'full_source_bytes': len(source), 'full_source_sha256': sha(source),
    'locked_version': package.group(1).decode(), 'locked_source': package.group(2).decode(),
    'locked_package_checksum': package.group(3).decode(),
    'cargo_lock_sha256': sha(lock), 'cache_checksum_file_present': (winit / '.cargo-checksum.json').exists(),
    'selected_files': selected,
})
put_json(CHECKS / 'exploration-diagnostics.json', {
    'kind': 'Read-only tool exploration failures, messages captured as text; not byte-exact subprocess raw output',
    'failures': [
        {'command': 'rg --files C:/Users/nianliu/.cargo/registry/src -g proxy.rs -g event_loop.rs -g event_loop_runner.rs',
         'exit_code': 1, 'message': 'Initial inferred cache path did not exist; actual CARGO_HOME was then read as C:/rust/.cargo.'},
        {'command': 'Get-Content C:/rust/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/winit-0.30.13/.cargo-checksum.json -TotalCount 1',
         'exit_code': 1, 'message': 'Cache checksum file does not exist; local source identity is limited to exact file hash plus independently recorded Cargo.lock package checksum.'},
    ],
    'no_rust_check_or_test_failures_claimed': 'Rust checks/tests were not executed in this target-only stage',
})
tests = re.findall(r'#\[test\]\s*fn (\w+)', (HERE / 'candidate' / PATHS[-1]).read_text(encoding='utf-8'))
assert len(tests) == 12, tests
sources = []
for name in PATHS:
    data = (HERE / 'candidate' / name).read_bytes()
    sources.append({'path': name, 'bytes': len(data), 'sha256': sha(data),
                    'base': base.get(name), 'new_file': name not in base})
put_json(HERE / 'proposal.json', {
    'scope': 'Native multi-window checked ID reservation transaction; target-only, not acceptance',
    'date': '2026-12-11', 'production_paths': sources,
    'base_head_at_freeze': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT).decode().strip(),
    'owned_base_and_read_only_callers_still_current': True, 'whole_worktree_snapshot_claimed': False,
    'patch': {'bytes': len(patch.encode()), 'sha256': sha(patch.encode())},
    'rust_test_cases_prepared': tests, 'rust_tests_run': False, 'rust_typecheck_run': False,
    'native_auxiliary_prepared': True, 'native_tests_run': False,
    'static_checks': ['owned-format-run', 'owned-format-check', 'apply-check', 'caller-search'],
    'production_modified': False, 'cargo_or_native_started': False, 'full_goal_consecutive_passes': 0,
})
artifacts = []
for path in sorted(HERE.rglob('*')):
    if not path.is_file() or path.name == 'manifest.json': continue
    data = path.read_bytes()
    artifacts.append({'path': path.relative_to(HERE).as_posix(), 'bytes': len(data), 'sha256': sha(data)})
put_json(HERE / 'manifest.json', {'artifacts': artifacts, 'manifest_self_hash_excluded': True})
print(json.dumps({'production_paths': len(sources), 'patch_bytes': len(patch.encode()),
                  'patch_sha256': sha(patch.encode()), 'prepared_tests': len(tests),
                  'static_checks_passed': 4, 'artifacts': len(artifacts), 'cargo_or_native_started': False}))
