"""Retry the actual compiler access violation without removing any prior artifact."""
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
OUT = HERE / 'dock-build-retry-001'
assert sys.platform == 'win32'
OUT.mkdir(exist_ok=False)

def sources():
    names = subprocess.check_output(['rg', '--files', 'crates', 'src'], text=True).splitlines()
    paths = {name.replace('\\', '/') for name in names if Path(name).suffix in ('.rs', '.toml', '.wgsl')}
    paths |= {'Cargo.toml', 'Cargo.lock', 'scripts/analyze-benchmark-stages.py'}
    return {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(paths)}

class MemoryStatus(ctypes.Structure):
    _fields_ = [('length', ctypes.c_uint32), ('memory_load', ctypes.c_uint32),
               ('total_physical', ctypes.c_uint64), ('available_physical', ctypes.c_uint64),
               ('total_page_file', ctypes.c_uint64), ('available_page_file', ctypes.c_uint64),
               ('total_virtual', ctypes.c_uint64), ('available_virtual', ctypes.c_uint64),
               ('available_extended_virtual', ctypes.c_uint64)]

def memory():
    status = MemoryStatus()
    status.length = ctypes.sizeof(status)
    api = ctypes.WinDLL('kernel32', use_last_error=True).GlobalMemoryStatusEx
    api.argtypes = [ctypes.POINTER(MemoryStatus)]
    api.restype = ctypes.c_int
    if not api(ctypes.byref(status)):
        return {'win32_error': ctypes.get_last_error()}
    return {name: getattr(status, name) for name, _ in status._fields_}

before = sources()
assert before == json.loads((HERE / 'quality-006/source-after.json').read_bytes())
(OUT / 'source-before.json').write_text(json.dumps(before, indent=2) + '\n', encoding='utf-8')
(OUT / 'memory-before.json').write_text(json.dumps(memory(), indent=2) + '\n', encoding='utf-8')
command = ['cargo', 'build', '--locked', '--offline', '-j1', '-p', 'apex-runtime', '--example', 'viva_dock']
environment = os.environ.copy()
previous_incremental = environment.get('CARGO_INCREMENTAL')
environment['CARGO_INCREMENTAL'] = '0'
with (OUT / 'dock-native-build.raw').open('xb') as raw:
    result = subprocess.run(command, cwd=ROOT, env=environment, stdout=raw, stderr=subprocess.STDOUT)
after = sources()
(OUT / 'source-after.json').write_text(json.dumps(after, indent=2) + '\n', encoding='utf-8')
(OUT / 'memory-after.json').write_text(json.dumps(memory(), indent=2) + '\n', encoding='utf-8')
data = (OUT / 'dock-native-build.raw').read_bytes()
record = {'name': 'dock-native-build', 'command': command, 'exit_code': result.returncode,
          'source_count': len(before), 'source_unchanged': before == after,
          'raw_bytes': len(data), 'raw_sha256': sha256(data).hexdigest(),
          'environment_override': {'CARGO_INCREMENTAL': '0'}, 'previous_incremental': previous_incremental,
          'prior_failure_raw_sha256': sha256((HERE / 'quality-006/dock-native-build.raw').read_bytes()).hexdigest(),
          'compiler_failure_cause_established': False}
(OUT / 'checks.json').write_text(json.dumps([record], indent=2) + '\n', encoding='utf-8')
print(json.dumps(record), flush=True)
if result.returncode:
    print(data.decode('utf-8', errors='replace')[-10000:], flush=True)
assert before == after
raise SystemExit(result.returncode)
