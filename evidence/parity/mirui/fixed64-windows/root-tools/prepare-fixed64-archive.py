"""Freeze Fixed64 originals, actual failed attempts and completed Windows checks."""
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import sys

ROOT = Path.cwd().resolve()
HERE = Path(__file__).resolve().parent
PREFIX = Path('evidence/parity/mirui/fixed64-windows')
OUT = HERE / 'fixed64-formal-001' / PREFIX
assert len(sys.argv) == 2 and re.fullmatch(r'verification-[0-9]{3}', sys.argv[1])
successful_verification = sys.argv[1]
checks_dir = HERE / successful_verification
before = json.loads((checks_dir / 'source-before.json').read_bytes())
assert before == json.loads((checks_dir / 'source-after.json').read_bytes())
checks = json.loads((checks_dir / 'checks.json').read_bytes())
required = {'format', 'type-check', 'targeted-components', 'targeted-scene', 'targeted-software',
            'targeted-editor', 'clippy', 'documentation-tests', 'dock-native-build'}
assert len(checks) == len(required) and {row['name'] for row in checks} == required
assert all(row['exit_code'] == 0 and row['source_unchanged'] is True for row in checks)
for row in checks:
    raw = (checks_dir / (row['name'] + '.raw')).read_bytes()
    assert len(raw) == row['raw_bytes'] and sha256(raw).hexdigest() == row['raw_sha256']
    assert row['source_count'] == len(before)
old = json.loads((HERE / 'workspace-002/source-before.json').read_bytes())
assert old == json.loads((HERE / 'workspace-002/source-after.json').read_bytes())
dependency_names = sorted(name for name in before if name.startswith(('crates/apex-core/', 'crates/apex-macros/'))
                          or name in ('Cargo.toml', 'Cargo.lock'))
assert all(before[name] == old[name] for name in dependency_names)
OUT.mkdir(parents=True, exist_ok=False)
SHA = lambda data: sha256(data).hexdigest()
inputs = [
    {'prefix': 'original-proposal', 'source': 'target/reference/mirui-fixed64-proposed',
     'manifest': 'artifact-manifest.json', 'members_key': 'artifacts', 'count': 47,
     'sha256': 'a25dafb10d6eea961dfeaae3ff97aafb54f4d904db31ce27db790bc0d6976b1b', 'extra': []},
    {'prefix': 'independent-review', 'source': 'target/reference/mirui-fixed64-independent-review',
     'manifest': 'manifest.json', 'members_key': 'members', 'count': 78,
     'sha256': 'fd64b35c6bc94b6dad589176d14d30e5ed54775ab86e616ec7a1a04e1431d92d', 'extra': ['seal.json']},
]
for item in inputs:
    source = ROOT / item['source']
    raw = (source / item['manifest']).read_bytes()
    assert SHA(raw) == item['sha256']
    rows = json.loads(raw)[item['members_key']]
    assert len(rows) == item['count'] and len({row['path'] for row in rows}) == item['count']
    expected = {row['path'] for row in rows} | {item['manifest']} | set(item['extra'])
    assert {path.relative_to(source).as_posix() for path in source.rglob('*') if path.is_file()} == expected
    if item['prefix'] == 'independent-review':
        assert SHA((source / 'seal.json').read_bytes()) == '54371fbf2cc471d5411701c75f57323a77d9d917ae17ef97e3f7d4294e12a527'
    for row in rows:
        data = (source / row['path']).read_bytes()
        assert len(data) == row['bytes'] and SHA(data) == row['sha256']
        if 'lf_sha256' in row:
            assert SHA(data.replace(b'\r\n', b'\n')) == row['lf_sha256']
    shutil.copytree(source, OUT / item['prefix'])
for name in ('fixed64-001', 'fixed64-independent-001', 'fixed64-format-001', 'workspace-001', 'workspace-002',
             'quality-001', 'quality-002', 'quality-003', 'quality-004', 'quality-005', 'quality-006',
             'scene-type-fix-001', 'watermark-loop-fix-001', 'watermark-loop-format-001',
             'watermark-test-result-fix-001', 'editor-test-error-fix-001', 'editor-test-error-format-001',
             'dock-build-retry-001', successful_verification):
    shutil.copytree(HERE / name, OUT / 'root-attempts' / name)
tools = OUT / 'root-tools'
tools.mkdir()
for name in ('apply-next-proposals.py', 'apply-fixed64-independent.py', 'format-fixed64.py',
             'run-workspace.py', 'run-quality.py', 'summarize-workspace.py', 'prepare-fixed64-archive.py',
             'fix-scene-type.py', 'fix-watermark-loop.py', 'format-watermark-loop.py',
             'fix-watermark-test-result.py', 'fix-editor-test-errors.py', 'format-one.py',
             'run-current-verification.py', 'retry-dock-build.py'):
    shutil.copyfile(HERE / name, tools / name)
storage_dir = ROOT / 'target/reference/ui-features-formal-proposed/auditor-revision-002'
assert SHA((storage_dir / 'storage.py').read_bytes()) == '48d15dbfa0462f46814366a930bc5c246d9eb26ecda09d2179a6464b2f376346'
for name in ('storage.py', 'storage-provenance.json'):
    shutil.copyfile(storage_dir / name, OUT / name)
shutil.copyfile(HERE / 'audit-fixed64-archive.py', OUT / 'audit.py')
sources = []
for name in ('crates/apex-core/src/lib.rs', 'crates/apex-core/src/fixed64.rs',
             'crates/apex-core/tests/fixed64.rs', 'crates/apex-core/tests/fixed64_independent.rs'):
    data = (ROOT / name).read_bytes()
    assert before[name] == SHA(data)
    artifact = 'owned-final/' + name
    path = OUT / artifact
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    sources.append({'path': name, 'artifact': artifact, 'raw_sha256': SHA(data),
                    'lf_sha256': SHA(data.replace(b'\r\n', b'\n'))})
(OUT / 'source-map.json').write_text(json.dumps(sources, indent=2) + '\n', encoding='utf-8')
(OUT / 'core-dependency-identity.json').write_text(json.dumps({name: before[name] for name in dependency_names}, indent=2) + '\n', encoding='utf-8')
(OUT / 'README.md').write_text(f'''MirUI Fixed64 与 Windows 实际验证

基线为截至 2026-12-11 冻结的 MirUI 0.61.1。新增私有 i64 Q48.16 Fixed64，覆盖公开常量、转换、普通与 i128 宽算术、sqrt/rsqrt、比较、Debug 和 profile 溢出契约。保留官方普通乘法的 i64 中间值、普通除法移位丢高位、宽运算低字截断、负数定点缩窄的向下取整与饱和，以及浮点精度损失；没有将既有 UI 坐标链改为定点。

原 47 项候选加 manifest、独立审查 78 项加 manifest/seal 均逐字节保留。root-attempts 保留真实应用、格式与 Clippy 失败、修正和 Windows Cargo 记录。workspace-002 的完整全目标全特性回归实际通过 1,106 项，随后 Clippy 失败；该历史不重标。四处 UI/编辑器源码修正后，在最终固定 {len(before)} 文件观察守卫下，工作区类型检查、Clippy、doctest、四个受影响包的目标测试与 Dock 示例构建均实际退出 0，没有再次执行完整工作区回归。Core 和 apex-macros 依赖源码、Cargo manifest/lock 在这两轮完全一致；既有实际 core release 12 项主测试、4 项独立字面边界测试和 9 项 Q24.8 测试及完整 debug 回归有效保留。Python 数学证书和静态审查仅作为辅助证据，不冒充 Rust 执行。

最终完整源码身份观察及影响套件检查保存在 {successful_verification}，四份本阶段源码单独保存在 owned-final，core-dependency-identity.json 固定两轮相同的 Core/宏依赖身份。阶段提交前后的实际 Git audit 仅要求这四份源码的 LF 身份，不能把并行未提交的 UI/探针工作区当成这一提交的完整 HEAD 回归。audit.py 支持真实 worktree/index/head 读取；必须提供外部记录的 manifest SHA。Git blob 批读与协议长度校验复用经过独立 fixture 实测的 storage.py，具体证明见 storage-provenance.json。

该阶段未测试原生 UI、macOS/Linux、性能、物理显示或完整 MirUI。Q24.8 高级数学与 Display、MRVM/live/compiler/其他完整功能仍待补齐。十框架与组件生态完整验收仍未通过，连续全面复检 0/3。
''', encoding='utf-8')
members = []
for path in sorted(OUT.rglob('*')):
    if path.is_file():
        data = path.read_bytes()
        members.append({'path': path.relative_to(OUT).as_posix(), 'bytes': len(data), 'sha256': SHA(data)})
manifest = {'date': '2026-12-12', 'kind': 'MirUI Fixed64 and actual Windows build provenance',
            'successful_verification': successful_verification,
            'inputs': [{key: value for key, value in item.items() if key not in ('source', 'extra')} for item in inputs],
            'members': members, 'whole_scope_acceptance': False}
raw = (json.dumps(manifest, indent=2) + '\n').encode('utf-8')
(OUT / 'artifact-manifest.json').write_bytes(raw)
seal = {'manifest_sha256': SHA(raw), 'artifact_count': len(members) + 2,
        'artifact_bytes_without_seal': sum(row['bytes'] for row in members) + len(raw), 'whole_scope_passes': '0/3'}
(OUT / 'archive-seal.json').write_text(json.dumps(seal, indent=2) + '\n', encoding='utf-8')
(HERE / 'fixed64-formal-001' / 'receipt.json').write_text(json.dumps(seal | {'prefix': PREFIX.as_posix()}, indent=2) + '\n', encoding='utf-8')
print(json.dumps(seal), flush=True)
