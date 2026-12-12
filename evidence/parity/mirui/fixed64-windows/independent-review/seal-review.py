from pathlib import Path
import hashlib
import json
import subprocess

OUT = Path(__file__).resolve().parent
SHA = lambda data: hashlib.sha256(data).hexdigest()
result = subprocess.run(['python', str(OUT / 'verify-review.py'), '--self-test'], capture_output=True)
(OUT / 'checks/static-review-001.stdout').write_bytes(result.stdout)
(OUT / 'checks/static-review-001.stderr').write_bytes(result.stderr)
(OUT / 'checks/static-review-001.exit').write_text(str(result.returncode) + '\n', encoding='utf-8')
report = json.loads(result.stdout)
assert result.returncode == 0
members = [{'path': p.relative_to(OUT).as_posix(), 'bytes': p.stat().st_size, 'sha256': SHA(p.read_bytes())} for p in sorted(OUT.rglob('*')) if p.is_file() and p.relative_to(OUT).as_posix() not in {'manifest.json', 'seal.json'}]
manifest = {
    'date': '2026-12-12',
    'kind': 'independent MirUI 0.61.1 Fixed64 static review, original proposal immutable',
    'original_manifest_sha256': 'a25dafb10d6eea961dfeaae3ff97aafb54f4d904db31ce27db790bc0d6976b1b',
    'original_patch_sha256': '8867f3afb056f6f399a40e6085d13c0008a817c679a61648713de5a13e1091b2',
    'status': {
        'semantic_defects_found': [],
        'independent_source_artifact_math_checks': '136 passed; not Rust execution',
        'strict_patch_and_review_checks': len(report['checks']),
        'new_test_source': 'one new path, 4 tests, 16 combined Fixed64 test functions',
        'rustfmt_new_test': 'check exit 0; initial failure retained',
        'rust_compilation_tests_clippy': 'not-run',
        'performance_native_consumers_full_mirui': 'not-verified',
    },
    'members': members,
}
(OUT / 'manifest.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
critical = ['fixed64-independent-tests.patch', 'README.md', 'audit.json', 'test-manifest.json', 'supplemental-certificates.json', 'to-f32-certificates.json', 'verify-review.py']
seal = {'date': '2026-12-12', 'kind': 'static independent review identity seal; no Rust acceptance claim', 'manifest_sha256': SHA((OUT / 'manifest.json').read_bytes()), 'frozen_files': {name: SHA((OUT / name).read_bytes()) for name in critical}}
(OUT / 'seal.json').write_text(json.dumps(seal, indent=2) + '\n', encoding='utf-8')
final = subprocess.run(['python', str(OUT / 'verify-review.py'), '--self-test'], capture_output=True)
final_report = json.loads(final.stdout)
print(json.dumps({'manifest_sha256': seal['manifest_sha256'], 'seal_sha256': SHA((OUT / 'seal.json').read_bytes()), 'patch_sha256': seal['frozen_files']['fixed64-independent-tests.patch'], 'patch_bytes': (OUT / 'fixed64-independent-tests.patch').stat().st_size, 'members': len(members), 'final_checks': len(final_report['checks']), 'final_exit': final.returncode, 'failed': [r for r in final_report['checks'] if not r['passed']]}, ensure_ascii=False, indent=2))
assert final.returncode == 0
