from pathlib import Path
import json
import math

OUT = Path(__file__).resolve().parent
cases = [
    (4611686018427387903, 549755813887, 0, 'v=2147483648, raw=v^2-1'),
    (4611686018427387904, 549755813888, 0, 'v=2147483648, raw=v^2'),
    (4611686018427387905, 549755813888, 0, 'v=2147483648, raw=v^2+1'),
    (9223372030926249000, 777472127743, 0, 'v=3037000499, raw=v^2-1'),
    (9223372030926249001, 777472127744, 0, 'v=3037000499, raw=v^2'),
    (9223372030926249002, 777472127744, 0, 'v=3037000499, raw=v^2+1'),
    (4611686018444165120, 549755813888, 0, 'raw=2^62+16777216, next square minus one'),
    (4611686018444165121, 549755813889, 0, 'raw=2^62+16777217, first representable raw beyond next square'),
    (281474976841728, 4294967296, 1, 'raw=2^48+131072, next square minus one'),
    (281474976841729, 4294967297, 0, 'raw=2^48+131073, rsqrt integer cutoff'),
    (9223372036854775807, 777472127993, 0, 'i64 maximum'),
]
certificates = []
for raw, root, reciprocal, explanation in cases:
    radicand = raw * 65536
    lower_square = root * root
    upper_square = (root + 1) * (root + 1)
    lower_product = reciprocal * root
    upper_product = (reciprocal + 1) * root
    assert lower_square <= radicand < upper_square
    assert lower_product <= 4294967296 < upper_product
    f64_root = int(math.sqrt(float(raw) * 65536.0))
    accepted = f64_root * f64_root <= radicand < (f64_root + 1) * (f64_root + 1)
    assert not accepted or f64_root == root
    # Decimal strings preserve these certificates across JSON consumers that
    # parse numbers using f64 and would otherwise round the original integers.
    certificates.append({
        'case': explanation,
        'raw_decimal': str(raw),
        'expected_root_decimal': str(root),
        'radicand_decimal': str(radicand),
        'lower_square_decimal': str(lower_square),
        'upper_square_decimal': str(upper_square),
        'lower_gap_decimal': str(radicand - lower_square),
        'upper_gap_decimal': str(upper_square - radicand),
        'square_bounds_verified': True,
        'expected_reciprocal_decimal': str(reciprocal),
        'reciprocal_numerator_decimal': '4294967296',
        'lower_product_decimal': str(lower_product),
        'upper_product_decimal': str(upper_product),
        'quotient_bounds_verified': True,
        'python_f64_candidate_decimal': str(f64_root),
        'official_integer_guard_accepts_python_candidate': accepted,
    })
report = {
    'kind': 'exact decimal square/quotient bounds; Python f64 observations supplemental only',
    'rust_compilation': 'not-run',
    'rust_tests': 'not-run',
    'candidate_isqrt_used_for_expected_values': False,
    'certificates': certificates,
}
(OUT / 'decimal-certificates.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
print(json.dumps({'certificates': len(certificates), 'python_guard_rejections': [r['raw_decimal'] for r in certificates if not r['official_integer_guard_accepts_python_candidate']]}, indent=2))
