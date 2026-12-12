from pathlib import Path
import hashlib
import json
import math
import struct

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]
PROPOSAL = ROOT / 'target/reference/mirui-fixed64-proposed'
SHA = lambda raw: hashlib.sha256(raw).hexdigest()
MAX = (1 << 63) - 1
MIN = -(1 << 63)

# Literals are verified by the defining square inequalities, not by using
# the candidate's isqrt result as the expected value.
vectors = [
    (-9223372036854775808, 0, 9223372036854775807),
    (-1, 0, 9223372036854775807),
    (0, 0, 9223372036854775807),
    (1, 256, 16777216),
    (2, 362, 11864550),
    (65535, 65535, 65537),
    (65536, 65536, 65536),
    (65537, 65536, 65536),
    (281474976710656, 4294967296, 1),
    (281474976841728, 4294967296, 1),
    (281474976841729, 4294967297, 0),
    (4611686018427387903, 549755813887, 0),
    (4611686018427387904, 549755813888, 0),
    (4611686018427387905, 549755813888, 0),
    (9223372036854775807, 777472127993, 0),
]
observations = []
for raw, expected_root, expected_reciprocal in vectors:
    if raw > 0:
        n = raw << 16
        # Unique integer root and quotient established independently by bounds.
        assert expected_root * expected_root <= n < (expected_root + 1) * (expected_root + 1)
        assert expected_reciprocal * expected_root <= 4294967296 < (expected_reciprocal + 1) * expected_root
        candidate = int(math.sqrt(float(raw) * 65536.0))
        accepted = candidate * candidate <= n < (candidate + 1) * (candidate + 1)
        if accepted:
            assert candidate == expected_root
        observations.append({'raw': raw, 'expected_sqrt_bits': expected_root,
                             'expected_rsqrt_bits': expected_reciprocal,
                             'python_f64_candidate': candidate,
                             'official_integer_guard_accepts_candidate': accepted})
    else:
        observations.append({'raw': raw, 'expected_sqrt_bits': expected_root,
                             'expected_rsqrt_bits': expected_reciprocal})

def float_raw_from_ieee_bits(bits):
    """Exact binary rational decode; no floating multiplication or Rust model."""
    negative = bool(bits >> 31)
    exponent = (bits >> 23) & 255
    mantissa = bits & ((1 << 23) - 1)
    if exponent == 255:
        return 0 if mantissa else MIN if negative else MAX
    if exponent == 0:
        power = -133
    else:
        mantissa += 1 << 23
        power = exponent - 134
    whole = mantissa << power if power >= 0 else mantissa >> -power
    value = -whole if negative else whole
    return min(MAX, max(MIN, value))

float_vectors = [
    (0x00000000, 0), (0x80000000, 0), (0x00000001, 0),
    (0x007fffff, 0), (0x377fffff, 0), (0x37800000, 1),
    (0xb77fffff, 0), (0xb7800000, -1),
    (0x56ffffff, 9223371487098961920),
    (0x57000000, 9223372036854775807),
    (0x57000001, 9223372036854775807),
    (0xd6ffffff, -9223371487098961920),
    (0xd7000000, -9223372036854775808),
    (0xd7000001, -9223372036854775808),
    (0x7f7fffff, 9223372036854775807),
    (0x7f800000, 9223372036854775807),
    (0xff800000, -9223372036854775808),
    (0x7fc00000, 0), (0xffc00000, 0),
]
for bits, expected in float_vectors:
    assert float_raw_from_ieee_bits(bits) == expected

# Broad numerical observations supplement the domain proof. They are Python
# operations, not execution of Rust sqrt/rsqrt or the MirUI native macro.
boundary_samples = set(range(1, 2049))
for k in [1, 2, 255, 256, 257, 65535, 65536, 65537,
          (1 << 24) - 1, 1 << 24, (1 << 24) + 1,
          (1 << 26) - 1, 1 << 26, (1 << 26) + 1,
          (1 << 31) - 1, 1 << 31, (1 << 31) + 1,
          3037000498, 3037000499]:
    for delta in [-65537, -65536, -2, -1, 0, 1, 2, 65536, 65537]:
        raw = k * k + delta
        if 0 < raw <= MAX:
            boundary_samples.add(raw)
for exponent in range(63):
    for delta in [-2, -1, 0, 1, 2]:
        raw = (1 << exponent) + delta
        if 0 < raw <= MAX:
            boundary_samples.add(raw)
for delta in range(1025):
    boundary_samples.add(MAX - delta)
rejected = []
for raw in sorted(boundary_samples):
    n = raw << 16
    # Bisection is independent of u128::isqrt and of f64 sqrt.
    low, high = 0, 1 << 40
    while high - low > 1:
        middle = (low + high) // 2
        if middle * middle <= n:
            low = middle
        else:
            high = middle
    assert low * low <= n < high * high
    candidate = int(math.sqrt(float(raw) * 65536.0))
    accepted = candidate * candidate <= n < (candidate + 1) * (candidate + 1)
    assert not accepted or candidate == low
    if not accepted:
        rejected.append({'raw': raw, 'python_f64_candidate': candidate, 'exact_root': low})

report = {
    'kind': 'independent mathematical bounds and Python numeric observations; no Rust execution',
    'upstream_fixed_raw_sha256': SHA((PROPOSAL / 'upstream/source/src/types/fixed.rs').read_bytes()),
    'candidate_fixed64_raw_sha256': SHA((PROPOSAL / 'candidate/crates/apex-core/src/fixed64.rs').read_bytes()),
    'source_defect_found': False,
    'whole_domain_proof': [
        'For 1 <= raw <= i64::MAX, n=raw*65536 is < 2^79 and fits u128.',
        'Any fast-path candidate accepted by c*c <= n < (c+1)*(c+1) is the unique floor square root.',
        'The f64 intermediate is finite and the candidate is < 2^40, so c+1 and both squares fit u128; otherwise official code falls back to isqrt.',
        'Replacing this guarded fast path with isqrt preserves all return bits, including nonpositive zero.',
        'For positive raw, 256 <= sqrt_bits <= 777472127993; rsqrt numerator ONE<<16 is exactly 4294967296, so divisor is nonzero and ordinary division cannot overflow.',
        'The candidate and source use the identical f32 multiply-by-65536 and saturating cast; no f64 from_float API or replacement exists.',
    ],
    'literal_root_and_quotient_bounds_verified': observations,
    'independent_ieee_f32_vectors': [{'f32_bits': f'{bits:08x}', 'expected_raw': expected} for bits, expected in float_vectors],
    'python_boundary_sample_count': len(boundary_samples),
    'python_f64_guard_rejections': rejected,
    'limitation': 'Python libm observations do not establish Rust std sqrt implementation or platform-specific performance; source guard proof establishes value equivalence without relying on libm rounding accuracy. Rust tests/compile/native not run.',
}
(OUT / 'report.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
print(json.dumps({'source_defect_found': False, 'literal_root_vectors': len(vectors), 'ieee_vectors': len(float_vectors), 'python_boundary_samples': len(boundary_samples), 'f64_guard_rejections': len(rejected), 'first_rejections': rejected[:8]}, indent=2))
