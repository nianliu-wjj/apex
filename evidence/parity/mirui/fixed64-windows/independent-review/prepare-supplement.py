from pathlib import Path
from fractions import Fraction
import difflib
import hashlib
import json
import re
import subprocess

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
P = ROOT / 'target/reference/mirui-fixed64-proposed'
path = 'crates/apex-core/tests/fixed64_independent.rs'
target = OUT / 'candidate' / path
(OUT / 'checks').mkdir(exist_ok=True)
for name, flags in [('before-format-001', ['--check']), ('format-001', []), ('after-format-001', ['--check'])]:
    result = subprocess.run(['rustfmt', '--edition', '2024', *flags, str(target)], capture_output=True)
    (OUT / 'checks' / (name + '.stdout')).write_bytes(result.stdout)
    (OUT / 'checks' / (name + '.stderr')).write_bytes(result.stderr)
    (OUT / 'checks' / (name + '.exit')).write_text(str(result.returncode) + '\n', encoding='utf-8')
    print(name, result.returncode)
source = target.read_text(encoding='utf-8')
assert source.count('#[test]') == 4
patch = 'diff --git a/' + path + ' b/' + path + '\nnew file mode 100644\n' + ''.join(difflib.unified_diff([], source.splitlines(keepends=True), fromfile='/dev/null', tofile='b/' + path))
(OUT / 'fixed64-independent-tests.patch').write_text(patch, encoding='utf-8', newline='\n')

def integer(token):
    token = token.strip()
    return {'i64::MIN': -(1 << 63), 'i64::MAX': (1 << 63) - 1}.get(token, int(token.replace('_', ''), 0) if not token.startswith('i64::') else 0)

def rows(label):
    pattern = r'for \(' + label + r'\) in \[(.*?)\] \{'
    match = re.search(pattern, source, flags=re.S)
    assert match, label
    return [[integer(token) for token in row.split(',') if token.strip()] for row in re.findall(r'\(([^()]+)\)', match[1])]

cases = []
def certificate(kind, values, passed, detail):
    cases.append({'kind': kind, 'values': list(map(str, values)), 'passed': passed, 'detail': detail})

for numerator, denominator, expected in rows('numerator, denominator, expected'):
    value = Fraction(numerator, denominator) * 65536
    good = expected <= value < expected + 1 if value >= 0 else expected - 1 < value <= expected
    certificate('ratio truncation interval', [numerator, denominator, expected], good, {'exact_fraction': str(value)})
for raw, root, reciprocal in rows('raw, root, reciprocal'):
    n = raw * 65536
    square_good = root * root <= n < (root + 1) * (root + 1)
    quotient_good = reciprocal * root <= 4294967296 < (reciprocal + 1) * root
    certificate('sqrt and rsqrt integer inequalities', [raw, root, reciprocal], square_good and quotient_good, {'n': str(n), 'low_square': str(root * root), 'high_square': str((root + 1) * (root + 1)), 'low_quotient_product': str(reciprocal * root), 'high_quotient_product': str((reciprocal + 1) * root)})
for encoding, expected in rows('encoding, expected'):
    sign = -1 if encoding >> 31 else 1
    exponent = (encoding >> 23) & 255
    mantissa = encoding & ((1 << 23) - 1)
    if exponent == 255:
        good = expected == (0 if mantissa else (-(1 << 63) if sign < 0 else (1 << 63) - 1))
        exact = 'non-finite IEEE encoding'
    else:
        significand = mantissa if exponent == 0 else (1 << 23) + mantissa
        power = (-149 if exponent == 0 else exponent - 150) + 16
        exact_value = sign * Fraction(significand * (1 << max(power, 0)), 1 << max(-power, 0))
        truncated = int(exact_value)
        observed = max(-(1 << 63), min((1 << 63) - 1, truncated))
        good = observed == expected
        exact = str(exact_value)
    certificate('from_f32 exact binary rational', [encoding, expected], good, {'exact_scaled_value': exact})

wide_matches = re.findall(r'for \(left, right, expected\) in \[(.*?)\] \{', source, flags=re.S)
assert len(wide_matches) == 2
for label, block in zip(['wide multiply', 'wide divide'], wide_matches):
    for row in re.findall(r'\(([^()]+)\)', block):
        left, right, expected = [integer(token) for token in row.split(',') if token.strip()]
        if label == 'wide multiply':
            exact = Fraction(left * right, 65536)
            word = exact.numerator // exact.denominator
        else:
            exact = Fraction(left * 65536, right)
            word = int(exact)
        wrapped = ((word + (1 << 63)) % (1 << 64)) - (1 << 63)
        certificate(label + ' independent unbounded rational and low word', [left, right, expected], wrapped == expected, {'exact_fraction': str(exact), 'unbounded_rescaled_word': str(word), 'wrapped_word': str(wrapped)})
assert all(case['passed'] for case in cases)
(OUT / 'supplemental-certificates.json').write_text(json.dumps({'kind': 'independent mathematical certificates for literal test vectors; no Rust execution', 'count': len(cases), 'cases': cases}, indent=2) + '\n', encoding='utf-8')
test_manifest = {'path': path, 'new_tests': 4, 'existing_proposal_tests': 12, 'expected_combined_source_tests': 16, 'debug_active_new_tests': 4, 'release_active_new_tests': 4, 'rust_execution': 'not-run', 'format_check': 'exit 0', 'artifact_bytes': len(target.read_bytes()), 'artifact_sha256': hashlib.sha256(target.read_bytes()).hexdigest(), 'patch_bytes': len((OUT / 'fixed64-independent-tests.patch').read_bytes()), 'patch_sha256': hashlib.sha256((OUT / 'fixed64-independent-tests.patch').read_bytes()).hexdigest(), 'implementation_changed': False}
(OUT / 'test-manifest.json').write_text(json.dumps(test_manifest, indent=2) + '\n', encoding='utf-8')
print('certified literal rows', len(cases), 'patch', test_manifest['patch_bytes'], test_manifest['patch_sha256'])
