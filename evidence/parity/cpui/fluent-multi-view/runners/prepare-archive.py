"""Copy retained shared-Fluent records; never rerun builds or native probes."""
from hashlib import sha256
import difflib
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path.cwd().resolve()
HERE = ROOT / 'evidence/parity/cpui/fluent-multi-view'
PROPOSED = ROOT / 'target/reference/cpui-fluent-multi-view-proposed'
CHECKS = ROOT / 'target/reference/cpui-fluent-multi-view-checks'
assert not HERE.exists(), 'archive must be newly created'
HERE.mkdir(parents=True)

def write(name, value):
    path = HERE / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(value if isinstance(value, bytes) else (json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode())

def copy(source, name):
    for path in sorted(source.rglob('*')):
        if path.is_file() and '__pycache__' not in path.parts and path.suffix.lower() != '.exe':
            write(name + '/' + path.relative_to(source).as_posix(), path.read_bytes())

copy(PROPOSED, 'original-proposal')
copy(CHECKS / 'round-001', 'raw/round-001')
copy(CHECKS / 'round-002', 'raw/round-002')
copy(CHECKS / 'native-001', 'native/attempt-001')
copy(CHECKS / 'native-002', 'native/attempt-002')
for number in (1, 2):
    frozen = ROOT / f'target/reference/cpui-fluent-multi-view-frozen-{number:03d}'
    for name in ('source.json', 'binary.json'):
        write(f'frozen/attempt-{number:03d}/' + name, (frozen / name).read_bytes())
write('runners/run-checks.py', (CHECKS / 'run-checks.py').read_bytes())
write('runners/prepare-archive.py', Path(__file__).read_bytes())
write('collector-support/scripts/check-native-view-windows.py', (ROOT / 'scripts/check-native-view-windows.py').read_bytes())
paths = ['crates/apex-app/Cargo.toml', 'crates/apex-app/examples/fluent_multi_view.rs']
final = json.loads((CHECKS / 'round-002/source-after.json').read_bytes())
source = []
patch = []
for path in paths:
    raw = (ROOT / path).read_bytes()
    assert sha256(raw).hexdigest() == final[path], path
    normalized = raw.replace(b'\r\n', b'\n')
    write('source/raw/' + path, raw)
    write('source/lf/' + path, normalized)
    source.append({'path': path, 'raw_bytes': len(raw), 'raw_sha256': sha256(raw).hexdigest(),
                   'lf_bytes': len(normalized), 'lf_sha256': sha256(normalized).hexdigest()})
    old_path = PROPOSED / 'base' / path
    old = old_path.read_bytes().replace(b'\r\n', b'\n') if old_path.exists() else b''
    patch.append(f'diff --git a/{path} b/{path}\n')
    if not old_path.exists():
        patch.append('new file mode 100644\n')
    patch.extend(difflib.unified_diff(old.decode().splitlines(keepends=True), normalized.decode().splitlines(keepends=True),
        fromfile='a/' + path if old_path.exists() else '/dev/null', tofile='b/' + path))
write('source-manifest.json', {'files': source, 'scope': 'two owned paths; final tested snapshot, not whole-goal acceptance'})
write('final.patch', ''.join(patch).encode())
command = ['git', 'apply', '--check', '--reverse', '--whitespace=error-all', '--', str(HERE / 'final.patch')]
result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
write('patch-validation/stdout.txt', result.stdout)
write('patch-validation/stderr.txt', result.stderr)
write('patch-validation/check.json', {'command': command, 'exit_code': result.returncode,
    'stdout_sha256': sha256(result.stdout).hexdigest(), 'stderr_sha256': sha256(result.stderr).hexdigest()})
assert result.returncode == 0, result.stderr
text = (CHECKS / 'round-002/app-tests.txt').read_text(encoding='utf-8')
rows = [tuple(map(int, row)) for row in re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored', text)]
write('summary.json', {'test_programs': len(rows), 'passed': sum(row[0] for row in rows),
    'failed': sum(row[1] for row in rows), 'ignored': sum(row[2] for row in rows),
    'source_paths': len(final), 'native_attempts': 2, 'final_gpu_software_passed': True,
    'performance_acceptance': False, 'physical_scanout_verified': False, 'pixel_reference_verified': False,
    'whole_goal_passes': 0})
print('retained source/check/native archive copied', HERE)
