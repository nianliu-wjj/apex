"""Copy six retained native attempts and the original frozen build, without recollection."""
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path.cwd().resolve()
HERE = ROOT / 'evidence/performance/windows-2026-12-11-paired-frames'
assert not HERE.exists()
HERE.mkdir(parents=True)
def write(name, data):
    path = HERE / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else (json.dumps(data, ensure_ascii=False, indent=2) + '\n').encode())
def copy(source, name):
    for path in sorted(source.rglob('*')):
        if path.is_file() and '__pycache__' not in path.parts and path.suffix.lower() != '.exe':
            write(name + '/' + path.relative_to(source).as_posix(), path.read_bytes())
for source, name in [
    ('paired-cadence-proposed', 'original-collector'),
    ('paired-cadence-retry-proposed', 'retry-collector'),
    ('windows-2026-12-11-aligned-release', 'frozen-build'),
    ('benchmark-frames-checks/round-001', 'regression/round-001'),
    ('benchmark-frames-checks/round-002', 'regression/round-002'),
    ('windows-2026-12-11-paired-120-vsync', 'native/original-vsync'),
    ('windows-2026-12-11-paired-120-vsync-retry-001', 'native/retry-vsync'),
    ('windows-2026-12-11-paired-120-no-vsync-retry-001', 'native/retry-no-vsync'),
]:
    copy(ROOT / 'target/reference' / source, name)
for name in ('checks.json', 'original-software.stdout.json', 'original-software.stderr.txt',
             'retry-gpu.stdout.json', 'retry-gpu.stderr.txt', 'retry-software.stdout.json', 'retry-software.stderr.txt'):
    write('diagnostic-review/' + name, (Path(__file__).parent / name).read_bytes())
for path in ('scripts/analyze-benchmark-frames.py', 'scripts/measure-winc-windows.py', 'scripts/test_measure_winc_windows.py'):
    write('collector-support/' + path, (ROOT / path).read_bytes())
write('runners/prepare-archive.py', Path(__file__).read_bytes())
paths = ('src/app.rs', 'src/app/benchmark_frames.rs', 'scripts/analyze-benchmark-frames.py')
source = json.loads((ROOT / 'target/reference/windows-2026-12-11-aligned-release/source-after.json').read_bytes())
owned = []
for path in paths:
    raw = (ROOT / path).read_bytes()
    if path in source:
        assert sha256(raw).hexdigest() == source[path], path
    normalized = raw.replace(b'\r\n', b'\n')
    write('source/raw/' + path, raw)
    write('source/lf/' + path, normalized)
    owned.append({'path': path, 'raw_bytes': len(raw), 'raw_sha256': sha256(raw).hexdigest(),
        'lf_bytes': len(normalized), 'lf_sha256': sha256(normalized).hexdigest()})
write('source-manifest.json', {'files': owned, 'scope': 'capture implementation only; frozen build has historical 674-path dependencies'})
write('user-confirmations.json', {
    'window_resize_reply': '有人或程序调整过窗口',
    'question_scope': 'two no-vsync attempts changed client size around 21 seconds',
    'no_vsync_external_adjustment_reported_by_user': True,
    'gpu_original_failure_cause': None,
    'gpu_retry_vsync_observed_foreign_owner_pid': 36296,
    'display': '165 Hz observed; user currently has no >=180 Hz display',
    'physical_180_hz_passed': False,
})
write('summary.json', {
    'attempts': 6, 'exposure_and_whole60_valid_attempts': 1, 'performance_passed_attempts': 0,
    'valid_attempt': 'native/retry-vsync/software',
    'display_hz': 165, 'frozen_source_paths': 674,
    'historical_binary_sha256': 'ad5200b360613d194b589c1ddae4bf38eb5442cb7edf74e79998cd3a8126e320',
    'historical_binary_bytes': 14076928,
    'release_size_acceptance': False, 'physical_display_acceptance': False, 'overall_acceptance': False,
    'whole_goal_passes': 0,
})
print('six original attempts copied, without EXE', HERE)
