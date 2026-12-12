"""Read-only independent source/patch/artifact review; never compiles Rust."""
from pathlib import Path
import argparse
import hashlib
import json
import re

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
P = ROOT / 'target/reference/mirui-fixed64-proposed'
SHA = lambda data: hashlib.sha256(data).hexdigest()

def strict_apply(before, section):
    lines = section.decode('utf-8').splitlines(keepends=True)
    src = before.decode('utf-8').splitlines(keepends=True)
    header = next((i for i, line in enumerate(lines) if line.startswith('--- ')), None)
    if header is None or not lines[header + 1].startswith('+++ b/'):
        raise ValueError('missing file header')
    if lines[header] == '--- /dev/null\n' and src:
        raise ValueError('created source is not empty')
    result = []
    pos = 0
    index = header + 2
    while index < len(lines):
        match = re.fullmatch(r'@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@\n', lines[index])
        if not match:
            raise ValueError('invalid hunk header')
        old, old_count, new, new_count = map(int, [match[1], match[2] or 1, match[3], match[4] or 1])
        start = old - 1 if old_count else old
        if start < pos or start > len(src):
            raise ValueError('invalid old position')
        result.extend(src[pos:start])
        pos = start
        if len(result) != (new - 1 if new_count else new):
            raise ValueError('invalid new position')
        index += 1
        old_seen = new_seen = 0
        while index < len(lines) and not lines[index].startswith('@@ '):
            line = lines[index]
            if line[:1] not in [' ', '-', '+']:
                raise ValueError('invalid hunk line')
            body = line[1:]
            if line[0] in ' -':
                if pos >= len(src) or src[pos] != body:
                    raise ValueError('old byte context mismatch')
                pos += 1
                old_seen += 1
            if line[0] in ' +':
                result.append(body)
                new_seen += 1
            index += 1
        if (old_seen, new_seen) != (old_count, new_count):
            raise ValueError('hunk count mismatch')
    result.extend(src[pos:])
    return ''.join(result).encode('utf-8')

def split_patch(data):
    parts = re.split(rb'(?=^diff --git )', data, flags=re.M)
    if parts[0]:
        raise ValueError('unexpected patch preamble')
    return parts[1:]

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    checks = []
    def check(name, passed):
        checks.append({'check': name, 'passed': bool(passed)})
    original = json.loads((P / 'artifact-manifest.json').read_bytes())
    check('pinned original manifest SHA', SHA((P / 'artifact-manifest.json').read_bytes()) == 'a25dafb10d6eea961dfeaae3ff97aafb54f4d904db31ce27db790bc0d6976b1b')
    expected = {r['path'] for r in original['artifacts']}
    actual = {p.relative_to(P).as_posix() for p in P.rglob('*') if p.is_file() and p.relative_to(P).as_posix() != 'artifact-manifest.json'}
    check('original exact 47 artifacts unchanged', expected == actual and len(expected) == 47)
    for record in original['artifacts']:
        raw = (P / record['path']).read_bytes()
        check('original and frozen reference ' + record['path'], SHA(raw) == record['sha256'] and raw == (OUT / 'reference/original' / record['path']).read_bytes())
    audit = json.loads((OUT / 'audit.json').read_bytes())
    check('independent 136 raw/source/mathematical checks', len(audit['checks']) == 136 and all(r['passed'] for r in audit['checks']) and not audit['semantic_defects_found'])
    old_patch = (P / 'apex-fixed64.patch').read_bytes()
    check('pinned original three-path patch SHA', SHA(old_patch) == '8867f3afb056f6f399a40e6085d13c0008a817c679a61648713de5a13e1091b2')
    sections = split_patch(old_patch)
    check('exact original three-path patch count', len(sections) == 3)
    for section in sections:
        name = section.splitlines()[0].decode().split(' b/', 1)[1]
        before_path = P / 'base' / name
        before = before_path.read_bytes().replace(b'\r\n', b'\n') if before_path.is_file() else b''
        check('strict original reconstruction ' + name, strict_apply(before, section) == (P / 'candidate' / name).read_bytes())
    patch = (OUT / 'fixed64-independent-tests.patch').read_bytes()
    sections = split_patch(patch)
    name = 'crates/apex-core/tests/fixed64_independent.rs'
    source = (OUT / 'candidate' / name).read_bytes()
    check('exact one new independent test path', len(sections) == 1 and sections[0].splitlines()[0] == ('diff --git a/' + name + ' b/' + name).encode())
    check('strict empty-file reconstruction of new test source', strict_apply(b'', sections[0]) == source and b'\r\n' not in source)
    test_manifest = json.loads((OUT / 'test-manifest.json').read_bytes())
    check('4 new tests, 16 combined source functions, none executed', source.count(b'#[test]') == 4 and test_manifest['expected_combined_source_tests'] == 16 and test_manifest['rust_execution'] == 'not-run')
    check('test source and patch frozen identity', SHA(source) == test_manifest['artifact_sha256'] and SHA(patch) == test_manifest['patch_sha256'])
    certificates = json.loads((OUT / 'supplemental-certificates.json').read_bytes())
    check('45 independent rational/square/quotient/word certificates', certificates['count'] == len(certificates['cases']) == 45 and all(r['passed'] for r in certificates['cases']))
    to_float = json.loads((OUT / 'to-f32-certificates.json').read_bytes())
    check('12 exact integer nearest-even f32 certificates', len(to_float) == 12 and all(r['expected_f32_encoding'] == r['independent_integer_rounding_encoding'] for r in to_float))
    decimal = json.loads((OUT / 'sqrt-review/decimal-certificates.json').read_bytes())
    check('11 independent sqrt decimal certificates', len(decimal['certificates']) == 11 and decimal['candidate_isqrt_used_for_expected_values'] is False)
    for record in decimal['certificates']:
        raw = int(record['raw_decimal'])
        root = int(record['expected_root_decimal'])
        reciprocal = int(record['expected_reciprocal_decimal'])
        n = raw * 65536
        check('independent decimal bounds ' + record['case'],
              int(record['radicand_decimal']) == n
              and int(record['lower_square_decimal']) == root * root <= n
              and int(record['upper_square_decimal']) == (root + 1) * (root + 1) > n
              and reciprocal * root <= 4294967296 < (reciprocal + 1) * root)
    check('new Rust source format check passed', (OUT / 'checks/after-format-001.exit').read_text(encoding='utf-8').strip() == '0')
    check('initial format failure retained', (OUT / 'checks/before-format-001.exit').read_text(encoding='utf-8').strip() == '1')
    if args.self_test:
        sample = sections[0]
        corrupt = re.sub(rb'(@@ -0,)(0)', rb'\g<1>1', sample, count=1)
        try:
            strict_apply(b'', corrupt)
            rejected = False
        except ValueError:
            rejected = True
        check('strict parser rejects created-file old hunk count corruption', rejected)
        chunk = split_patch(old_patch)[0]
        old_name = chunk.splitlines()[0].decode().split(' b/', 1)[1]
        before = (P / 'base' / old_name).read_bytes().replace(b'\r\n', b'\n')
        lines = chunk.splitlines(keepends=True)
        start = next(i for i, line in enumerate(lines) if line.startswith(b'@@ '))
        row = next(i for i, line in enumerate(lines[start + 1:], start + 1) if line[:1] in [b' ', b'-'])
        lines[row] = lines[row][:1] + b'BROKEN' + lines[row][1:]
        try:
            strict_apply(before, b''.join(lines))
            rejected = False
        except ValueError:
            rejected = True
        check('strict parser rejects original old byte corruption', rejected)
    if (OUT / 'manifest.json').is_file():
        manifest = json.loads((OUT / 'manifest.json').read_bytes())
        expected = {r['path'] for r in manifest['members']}
        actual = {p.relative_to(OUT).as_posix() for p in OUT.rglob('*') if p.is_file() and p.relative_to(OUT).as_posix() not in {'manifest.json', 'seal.json'}}
        check('exact independent review member set', expected == actual)
        for record in manifest['members']:
            raw = (OUT / record['path']).read_bytes()
            check('sealed independent review ' + record['path'], len(raw) == record['bytes'] and SHA(raw) == record['sha256'])
        seal = json.loads((OUT / 'seal.json').read_bytes())
        check('independent manifest seal SHA', SHA((OUT / 'manifest.json').read_bytes()) == seal['manifest_sha256'])
    print(json.dumps({'kind': 'independent static review; no Rust compilation/test/native execution', 'passed': all(r['passed'] for r in checks), 'checks': checks}, ensure_ascii=False, indent=2))
    return 0 if all(r['passed'] for r in checks) else 1

if __name__ == '__main__':
    raise SystemExit(main())
