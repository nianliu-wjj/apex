"""Format and freeze target-only Fluent multi-window sample; no Cargo/native execution."""
import ast
import difflib
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PATHS = ['crates/apex-app/Cargo.toml', 'crates/apex-app/examples/fluent_multi_view.rs']
CHECKS = HERE / 'checks'
CHECKS.mkdir(exist_ok=True)

def sha(data): return hashlib.sha256(data).hexdigest()
def put_json(path, value): path.write_bytes((json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode())
def check(name, command):
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (CHECKS / (name + '.raw')).write_bytes(result.stdout)
    (CHECKS / (name + '.exit')).write_bytes((str(result.returncode) + '\n').encode())
    put_json(CHECKS / (name + '.json'), {'command': command, 'exit_code': result.returncode,
        'raw_sha256': sha(result.stdout), 'cargo_or_native_started': False})
    if result.returncode:
        print(result.stdout.decode(errors='replace'), end='')
        raise SystemExit(result.returncode)

base = json.loads((HERE / 'base-identity.json').read_bytes())
for name, expected in base['files'].items():
    assert sha((ROOT / name).read_bytes()) == expected['raw_sha256'], name
assert not (ROOT / PATHS[1]).exists(), PATHS[1]
example = str(HERE / 'candidate' / PATHS[1])
check('owned-format-run', ['rustfmt', '--edition', '2024', '--config', 'skip_children=true', example])
check('owned-format-check', ['rustfmt', '--edition', '2024', '--check', '--config', 'skip_children=true', example])
patch = ''
for name in PATHS:
    old_path, new_path = HERE / 'base' / name, HERE / 'candidate' / name
    old = old_path.read_bytes().replace(b'\r\n', b'\n').decode() if old_path.exists() else ''
    new = new_path.read_bytes().replace(b'\r\n', b'\n').decode()
    assert old != new, name
    patch += f'diff --git a/{name} b/{name}\n'
    if not old_path.exists(): patch += 'new file mode 100644\n'
    patch += ''.join(difflib.unified_diff(old.splitlines(keepends=True), new.splitlines(keepends=True),
        fromfile='a/' + name if old_path.exists() else '/dev/null', tofile='b/' + name))
(HERE / 'changes.patch').write_bytes(patch.encode())
check('apply-check', ['git', 'apply', '--check', '--whitespace=error', str(HERE / 'changes.patch')])

scripts = []
for path in sorted(HERE.glob('*.py')):
    ast.parse(path.read_bytes(), filename=str(path))
    scripts.append(path.name)
manifest = tomllib.loads((HERE / 'candidate' / PATHS[0]).read_text(encoding='utf-8'))
old_manifest = tomllib.loads((HERE / 'base' / PATHS[0]).read_text(encoding='utf-8'))
assert manifest['dependencies'] == old_manifest['dependencies']
assert manifest['dev-dependencies'] == old_manifest['dev-dependencies']
assert manifest['features'] == old_manifest['features']
added = [item for item in manifest['example'] if item['name'] == 'fluent_multi_view']
assert added == [{'name': 'fluent_multi_view', 'required-features': ['i18n-fluent']}]

# Reuse the collector's actual AST parser statements without importing Win32 or executing Popen.
# Handwritten stdout goldens cover Unicode, duplicate presents and missing/mismatched evidence.
collector_tree = ast.parse((HERE / 'collect-native.py').read_bytes())
backend_loop = next(node for node in collector_tree.body if isinstance(node, ast.For))
parser_nodes = []
for node in backend_loop.body:
    if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name) and node.targets[0].id in {'labels', 'quiet', 'quiet_unchanged'}:
        parser_nodes.append(node)
    elif isinstance(node, ast.For) and isinstance(node.target, ast.Name) and node.target.id == 'match':
        parser_nodes.append(node)
assert len(parser_nodes) == 4
parser = compile(ast.Module(body=parser_nodes, type_ignores=[]), 'collector-parser-static', 'exec')
expected_labels = {1: ['English', 'Français', 'Updated Français'],
    2: ['English', 'Français', 'Updated Français', 'English', 'After-close English', 'After-close Français']}
fixture = ''.join(f'present window={id} label={json.dumps(label, ensure_ascii=False)} revision=4 frames=3 gpu=0 backend=Software\n'
                  for id, sequence in expected_labels.items() for label in sequence)
fixture += 'present window=2 label="After-close Français" revision=7 frames=6 gpu=0 backend=Software\n'
quiet = 'idle200 revision=4 callbacks_before=[3, 4] callbacks_after=[3, 4] frames_before=[3, 3]\n'
cases = []
for name, raw, expected_complete, expected_quiet in [
    ('unicode-and-duplicate-present', fixture + quiet, True, True),
    ('missing-first-title', fixture.replace('present window=1 label="English"', 'unrecorded window=1 label="English"') + quiet, False, True),
    ('changed-idle-count', fixture + quiet.replace('callbacks_after=[3, 4]', 'callbacks_after=[4, 4]'), True, False),
]:
    namespace = {'raw': raw, 're': re, 'json': json}
    exec(parser, namespace)
    assert (namespace['labels'] == expected_labels) == expected_complete, name
    assert namespace['quiet_unchanged'] == expected_quiet, name
    cases.append({'name': name, 'passed': True, 'native_or_pixel_evidence': False})
put_json(CHECKS / 'python-toml-syntax.json', {'exit_code': 0, 'scripts': scripts,
    'cargo_manifest_dependencies_unchanged': True, 'required_feature': added,
    'native_collector_or_binary_freezer_executed': False, 'collector_parser_selected_AST_only': True,
    'collector_parser_static_cases': cases, 'cargo_native_started': False})
put_json(CHECKS / 'exploration-diagnostics.json', {'kind': 'Read-only tool failures captured as text, not byte-exact subprocess raw',
    'failures': [
        {'path': 'crates/apex-app/src/fluent_binding.rs', 'exit_code': 1,
         'message': 'Initial inferred path absent; actual binding was located via rg --files at fluent_i18n/binding.rs'},
        {'path': 'crates/apex-runtime/src/frame.rs', 'exit_code': 1,
         'message': 'Initial inferred FrameStats path absent; actual stats.rs located via rg and read'},
    ]})
sources = []
for name in PATHS:
    data = (HERE / 'candidate' / name).read_bytes()
    sources.append({'path': name, 'bytes': len(data), 'sha256': sha(data),
                    'base': base['files'].get(name), 'new_file': name not in base['files']})
put_json(HERE / 'proposal.json', {'scope': 'Shared Fluent native two-window example; target-only, not acceptance',
    'date': '2026-12-11', 'production_paths': sources, 'api_reference_head': base['head_at_copy'],
    'head_at_freeze': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT).decode().strip(),
    'owned_baseline_and_api_references_still_current': True, 'whole_worktree_snapshot_claimed': False,
    'patch': {'bytes': len(patch.encode()), 'sha256': sha(patch.encode())},
    'static_checks': ['owned-format-run', 'owned-format-check', 'apply-check', 'python-toml-syntax'],
    'rust_typecheck_run': False, 'rust_tests_run': False, 'native_run': False,
    'production_cargo_or_native_modified_or_started': False, 'whole_goal_passes': 0})
artifacts = []
for path in sorted(HERE.rglob('*')):
    if not path.is_file() or path.name == 'manifest.json': continue
    data = path.read_bytes()
    artifacts.append({'path': path.relative_to(HERE).as_posix(), 'bytes': len(data), 'sha256': sha(data)})
put_json(HERE / 'manifest.json', {'artifacts': artifacts, 'manifest_self_hash_excluded': True})
print(json.dumps({'production_paths': 2, 'patch_bytes': len(patch.encode()), 'patch_sha256': sha(patch.encode()),
    'static_checks_zero': 4, 'artifacts': len(artifacts), 'rust_typecheck_cargo_native_started': False}))
