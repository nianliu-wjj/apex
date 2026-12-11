from pathlib import Path
import hashlib
import json
import re
import subprocess

ROOT = Path('D:/apex')
OUT = ROOT / 'target/reference/benchmark-frames-proposed'
PATHS = ['src/app.rs', 'src/app/benchmark_frames.rs']

def sha(data):
    return hashlib.sha256(data).hexdigest()

def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else data.encode())

checks = []
def run(stem, argv, cwd=ROOT, expected=(0,)):
    result = subprocess.run(argv, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    write(OUT / 'checks' / f'{stem}.raw', result.stdout)
    write(OUT / 'checks' / f'{stem}.exit', f'{result.returncode}\n')
    checks.append({'name': stem, 'argv': argv, 'cwd': str(cwd), 'exit_code': result.returncode,
                   'raw_bytes': len(result.stdout), 'raw_sha256': sha(result.stdout)})
    assert result.returncode in expected, (stem, result.returncode, result.stdout.decode(errors='replace'))
    return result.stdout

base = (OUT / 'base/src/app.rs').read_bytes()
assert (ROOT / 'src/app.rs').read_bytes() == base
assert not (ROOT / PATHS[1]).exists()
args = ['rustfmt', '--edition', '2024', '--config', 'skip_children=true'] + [str(OUT / 'candidate' / path) for path in PATHS]
run('rustfmt-owned', args)
run('rustfmt-owned-check', args[:1] + ['--check'] + args[1:])
write(OUT / 'patch-base/src/app.rs', base.replace(b'\r\n', b'\n'))
patch = run('existing-diff', ['git', '-c', 'core.autocrlf=false', 'diff', '--no-index', '--', 'patch-base/src/app.rs', 'candidate/src/app.rs'], OUT, (1,))
patch = patch.replace(b'a/patch-base/', b'a/').replace(b'b/candidate/', b'b/')
new = (OUT / 'candidate' / PATHS[1]).read_bytes()
lines = new.decode().splitlines(keepends=True)
path = PATHS[1]
patch += (f'diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{len(lines)} @@\n' + ''.join('+' + line for line in lines)).encode()
write(OUT / 'changes.patch', patch)
run('apply-check', ['git', 'apply', '--check', str(OUT / 'changes.patch')])
run('whitespace-check', ['git', 'apply', '--check', '--whitespace=error-all', str(OUT / 'changes.patch')])
candidate = (OUT / 'candidate/src/app.rs').read_text(encoding='utf-8')
original = base.decode().replace('\r\n', '\n')
def budget(text):
    start = text.index('    fn budget_met(')
    end = text.index('\n}\n', start)
    return text[start:end]
assert budget(candidate) == budget(original), 'existing complete budget function changed'
assert candidate.index('self.finished.set(Some(passed));') < candidate.index('match export.export(metadata)')
assert 'let interval = ms(interval);' in candidate
module = new.decode()
start = module.index('    pub(super) fn record(')
end = module.index('    fn complete(', start)
record = module[start:end]
assert not any(token in record for token in ['writeln!', 'write!', 'OpenOptions', 'println!', 'format!', 'reserve'])
assert 'create_new(true)' in module and 'frame_cadence.sample_count()' in candidate
run('csv-synthetic-self-tests', ['python', '-B', str(OUT / 'analyze_frames.py'), '--self-test'])
assert (ROOT / PATHS[0]).read_bytes() == base and not (ROOT / PATHS[1]).exists()
files = []
for path in PATHS:
    data = (OUT / 'candidate' / path).read_bytes()
    files.append({'path': path, 'candidate_sha256': sha(data), 'candidate_bytes': len(data),
                  'base_sha256': sha(base) if path == PATHS[0] else None})
proposal = {'scope': 'target-only optional aligned whole60 native submission diagnostics; no optimization or new pass',
            'head': run('head', ['git', 'rev-parse', 'HEAD']).decode().strip(),
            'patch_bytes': len(patch), 'patch_sha256': sha(patch), 'candidate_files': files,
            'unchanged_budget_function_sha256': sha(budget(original).encode()), 'checks': checks,
            'new_test_names': re.findall(r'#\[test\]\s+fn\s+(\w+)', module),
            'production_unchanged': True, 'cargo_run': False, 'unit_tests_run': False, 'native_run': False,
            'full_goal_consecutive_passes': 0}
write(OUT / 'proposal.json', json.dumps(proposal, indent=2) + '\n')
write(OUT / 'verification.json', json.dumps({'hashes_and_base_verified': True, 'existing_budget_exactly_unchanged': True,
      'record_has_no_IO_print_or_reserve': True, 'finalization_precedes_export': True, 'checks': checks,
      'compiled_or_executed': False}, indent=2) + '\n')
print(json.dumps({'pass': 'target-only formatting/apply/base/budget identity', 'patch_bytes': len(patch), 'patch_sha256': sha(patch), 'cargo_or_native': False}))
