"""Target-only formatting, patch construction and independent byte/base checks. No Cargo."""
from pathlib import Path
import hashlib
import json
import re
import subprocess

ROOT = Path('D:/apex')
OUT = ROOT / 'target/reference/runtime-multi-view-proposed'

def sha(data):
    return hashlib.sha256(data).hexdigest()

def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else data.encode())

commands = []
def run(stem, arguments, *, cwd=ROOT, expected=(0,)):
    result = subprocess.run(arguments, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    write(OUT / 'checks' / f'{stem}.raw', result.stdout)
    write(OUT / 'checks' / f'{stem}.exit', f'{result.returncode}\n')
    commands.append({'name': stem, 'argv': arguments, 'cwd': str(cwd), 'exit_code': result.returncode,
                     'expected_exit_codes': list(expected), 'raw_bytes': len(result.stdout), 'raw_sha256': sha(result.stdout)})
    assert result.returncode in expected, (stem, result.returncode, result.stdout.decode(errors='replace'))
    return result.stdout

base_manifest = json.loads((OUT / 'base-manifest.json').read_bytes())
paths = sorted(str(path.relative_to(OUT / 'candidate')).replace('\\', '/') for path in (OUT / 'candidate').rglob('*.rs'))
assert len(paths) == 10, paths
for path, expected in base_manifest.items():
    data = (ROOT / path).read_bytes()
    assert len(data) == expected['bytes'] and sha(data) == expected['sha256'], path
for path in set(paths) - set(base_manifest):
    assert not (ROOT / path).exists(), path

run('rustfmt-version', ['rustfmt', '--version'])
format_args = ['rustfmt', '--edition', '2024', '--config', 'skip_children=true'] + [str(OUT / 'candidate' / path) for path in paths]
run('rustfmt-owned', format_args)
run('rustfmt-owned-check', format_args[:1] + ['--check'] + format_args[1:])

patches = []
for index, path in enumerate(paths):
    candidate = (OUT / 'candidate' / path).read_bytes()
    assert b'\r' not in candidate, path
    if path in base_manifest:
        normalized = (OUT / 'base' / path).read_bytes().replace(b'\r\n', b'\n')
        write(OUT / 'patch-base' / path, normalized)
        patch = run(f'diff-{index:02}', ['git', '-c', 'core.autocrlf=false', 'diff', '--no-index', '--',
                     f'patch-base/{path}', f'candidate/{path}'], cwd=OUT, expected=(1,))
        patch = patch.replace(b'a/patch-base/', b'a/').replace(b'b/candidate/', b'b/')
    else:
        lines = candidate.decode().splitlines(keepends=True)
        patch = (f'diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n'
                 f'@@ -0,0 +1,{len(lines)} @@\n' + ''.join('+' + line for line in lines)).encode()
    patches.append(patch)
patch = b''.join(patches)
write(OUT / 'changes.patch', patch)
run('apply-check', ['git', 'apply', '--check', str(OUT / 'changes.patch')])
run('patch-whitespace-check', ['git', 'apply', '--check', '--whitespace=error-all', str(OUT / 'changes.patch')])
head = run('head', ['git', 'rev-parse', 'HEAD']).decode().strip()

files = []
for path in paths:
    candidate = (OUT / 'candidate' / path).read_bytes()
    original = (ROOT / path).read_bytes() if path in base_manifest else None
    if original is not None:
        assert sha(original) == base_manifest[path]['sha256'], path
    else:
        assert not (ROOT / path).exists(), path
    files.append({'path': path, 'base_sha256': sha(original) if original is not None else None,
                  'base_bytes': len(original) if original is not None else 0,
                  'candidate_sha256': sha(candidate), 'candidate_bytes': len(candidate)})

desktop = (OUT / 'candidate/crates/apex-runtime/src/desktop.rs').read_text(encoding='utf-8')
view = (OUT / 'candidate/crates/apex-runtime/src/view.rs').read_text(encoding='utf-8')
multi = (OUT / 'candidate/crates/apex-platform/src/multi_window.rs').read_text(encoding='utf-8')
assert len(re.findall(r'window_scope:\s*self\s*\.window_scope\s*\.as_ref\(\)\s*\.map\(', desktop)) == 2
assert desktop.index('self.frame_requests = None;', desktop.index('impl<F> Drop for App<F>')) < desktop.index('impl<F: FnMut')
assert 'let mut stats = self.stats;' in desktop and 'stats.set_view_sync(sink.get().view_sync());' in desktop
assert 'window.dispatcher().request_close()' not in view
assert 'window.request_close()?;' in view
assert view.index('if requested_frame && observer.should_close()') < view.index('if !sync {')
assert 'App::new(backend, options.vsync(), background, callback)' in view
assert re.search(r'run_multi_dynamic_with_options\(initial, move \|id, _options, control\|', multi)
assert '(self.factory)(logical_id, &options, self.control.clone())' in multi
assert 'if initial.is_empty()' in multi
tests = {}
for path in ['crates/apex-runtime/src/desktop_tests.rs', 'crates/apex-runtime/src/view.rs']:
    tests[path] = re.findall(r'#\[test\]\s+fn\s+(\w+)', (OUT / 'candidate' / path).read_text(encoding='utf-8'))
proposal = {'scope': 'target-only unapplied/uncompiled native multi-ViewHost candidate', 'head': head,
            'patch_bytes': len(patch), 'patch_sha256': sha(patch), 'candidate_files': files,
            'commands': commands, 'candidate_test_names': tests,
            'native_examples': ['multi_view --software', 'multi_view --gpu',
                                'multi_view_failure --software --ready', 'multi_view_failure --software --frame',
                                'multi_view_failure --software --close-queue', 'multi_view_failure --gpu --ready',
                                'multi_view_failure --gpu --frame', 'multi_view_failure --gpu --close-queue'],
            'production_files_modified': False, 'cargo_run': False, 'unit_tests_run': False, 'native_run': False,
            'physical_display_pass': False, 'full_goal_consecutive_passes': 0}
write(OUT / 'proposal.json', json.dumps(proposal, indent=2) + '\n')
write(OUT / 'verification.json', json.dumps({'candidate_base_patch_hashes_verified': True, 'checks': commands,
      'formatted_candidate_files': len(files), 'production_untouched': True, 'new_paths_unapplied': True,
      'static_contract_assertions': True, 'typecheck_or_execution_claimed': False}, indent=2) + '\n')
print(json.dumps({'pass': 'target static fmt/apply/byte checks only', 'patch_bytes': len(patch), 'patch_sha256': sha(patch),
                  'owned_paths': len(paths), 'cargo': False, 'native': False}))
