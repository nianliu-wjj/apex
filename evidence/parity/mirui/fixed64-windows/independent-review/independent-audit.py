from pathlib import Path
from fractions import Fraction
import hashlib
import json
import re

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[2]
P = ROOT / 'target/reference/mirui-fixed64-proposed'
SHA = lambda data: hashlib.sha256(data).hexdigest()
checks = []
def check(name, passed, detail=None):
    checks.append({'check': name, 'passed': bool(passed), **({'detail': detail} if detail is not None else {})})

manifest = json.loads((P / 'artifact-manifest.json').read_bytes())
check('original pinned manifest SHA', SHA((P / 'artifact-manifest.json').read_bytes()) == 'a25dafb10d6eea961dfeaae3ff97aafb54f4d904db31ce27db790bc0d6976b1b')
check('original pinned three-path patch SHA', SHA((P / 'apex-fixed64.patch').read_bytes()) == '8867f3afb056f6f399a40e6085d13c0008a817c679a61648713de5a13e1091b2')
expected = {record['path'] for record in manifest['artifacts']}
actual = {p.relative_to(P).as_posix() for p in P.rglob('*') if p.is_file() and p.name != 'artifact-manifest.json'}
check('original exact 47 artifact member set', len(expected) == 47 and actual == expected)
for record in manifest['artifacts']:
    raw = (P / record['path']).read_bytes()
    check(record['path'] + ': raw bytes/SHA', len(raw) == record['bytes'] and SHA(raw) == record['sha256'])
    lf = raw.replace(b'\r\n', b'\n')
    check(record['path'] + ': LF bytes/SHA', len(lf) == record['lf_bytes'] and SHA(lf) == record['lf_sha256'])
    target = OUT / 'reference/original' / record['path']
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(raw)
(OUT / 'reference/original/artifact-manifest.json').write_bytes((P / 'artifact-manifest.json').read_bytes())
source_manifest = json.loads((P / 'upstream/selected-source-manifest.json').read_bytes())
for record in source_manifest['files']:
    raw = (P / 'upstream/source' / record['path']).read_bytes()
    blob = hashlib.sha1(b'blob ' + str(len(raw)).encode() + b'\0' + raw).hexdigest()
    check('frozen official blob ' + record['path'], blob == record['git_sha1'] and SHA(raw) == record['sha256'] and len(raw) == record['bytes'])

source = (P / 'upstream/source/src/types/fixed.rs').read_text(encoding='utf-8')
candidate = (P / 'candidate/crates/apex-core/src/fixed64.rs').read_text(encoding='utf-8')
official = source[source.index('pub struct Fixed64(i64);'):source.index('/// Crate-private access to the integer storage')]
methods = re.findall(r'pub (?:const )?fn (\w+)\(', official)
candidate_methods = re.findall(r'pub (?:const )?fn (\w+)\(', candidate)
check('17 public inherent names exact', len(methods) == 17 and sorted(methods) == sorted(candidate_methods))
check('no invented checked_ratio/from_f64 public API', 'pub fn checked_ratio(' not in candidate and 'pub const fn checked_ratio(' not in candidate and 'from_f64' not in official and 'from_f64' not in candidate)
check('official f64 candidate is checked by integer bounds', 'if low * low <= n && high * high > n' in official and 'Self(n.isqrt() as i64)' in official)
check('candidate exact bounded integer sqrt', 'Self(((self.0 as u128) << FRAC_BITS).isqrt() as i64)' in candidate)
check('ordinary i64 arithmetic expression retained', all(expression in candidate for expression in ['Self(self.0 + rhs.0)', 'Self(self.0 - rhs.0)', 'Self((self.0 * rhs.0) >> FRAC_BITS)', 'Self((self.0 << FRAC_BITS) / rhs.0)', 'Self(-self.0)', 'Self(self.0 * rhs)', 'Self(self.0 / rhs)']))
check('ratio final bounds are unconditional assertions', 'assert!(denominator != 0' in candidate and 'bits >= i64::MIN as i128 && bits <= i64::MAX as i128' in candidate)
check('from/to f32 same actual expressions', 'Self((value * SCALE as f32) as i64)' in candidate and 'self.0 as f32 / SCALE as f32' in candidate and 'Self((v * SCALE_64 as f32) as i64)' in official and 'self.0 as f32 / SCALE_64 as f32' in official)

MIN = -(1 << 63)
MAX = (1 << 63) - 1
check('all i64 products fit i128 before wide rescaling', (1 << 63) ** 2 <= (1 << 127) - 1)
check('all ratio/div_wide numerators and MIN/-1 quotient fit i128', (1 << 63) * 65536 < (1 << 127) - 1)
check('all positive sqrt inputs fit below 2^79', MAX * 65536 < (1 << 79))
check('max sqrt output stays signed-i64 and square safe', (1 << 40) ** 2 < (1 << 128) and (1 << 40) < MAX)
check('positive rsqrt lower root and safe numerator', 256 ** 2 == 65536 and 4294967296 < MAX)

def ieee_fraction(bits):
    sign = -1 if bits >> 31 else 1
    exponent = (bits >> 23) & 255
    fraction = bits & ((1 << 23) - 1)
    if exponent == 255:
        return None, 'nan' if fraction else ('-inf' if sign < 0 else '+inf')
    significand = fraction if exponent == 0 else (1 << 23) + fraction
    power = -149 if exponent == 0 else exponent - 150
    return sign * Fraction(significand * (1 << max(power, 0)), 1 << max(-power, 0)), 'finite'

def closest_f32_encoding(integer):
    # Independent integer bit construction: nearest-even significand; no host float.
    sign = 0x80000000 if integer < 0 else 0
    magnitude = abs(integer)
    if not magnitude:
        return 0
    exponent = magnitude.bit_length() - 1
    shift = max(exponent - 23, 0)
    significand, remainder = divmod(magnitude, 1 << shift)
    if shift and (remainder > (1 << (shift - 1)) or (remainder == (1 << (shift - 1)) and significand % 2)):
        significand += 1
    if significand == 1 << 24:
        significand >>= 1
        exponent += 1
    if exponent < 23:
        significand <<= 23 - exponent
    # Division by exact 2^16 changes only the exponent for all nonzero i64 inputs.
    return sign | ((exponent + 127 - 16) << 23) | (significand & ((1 << 23) - 1))

float_literals = [
    (16777217, 0x43800000), (16777218, 0x43800001), (16777219, 0x43800002),
    (-16777217, 0xc3800000), (-16777219, 0xc3800002),
    (9223371761976868864, 0x57000000), (9223371761976868863, 0x56ffffff),
    (-9223371761976868864, 0xd7000000), (-9223371761976868863, 0xd6ffffff),
    (MAX, 0x57000000), (MIN, 0xd7000000), (-1, 0xb7800000),
]
certificates = []
for raw, expected_bits in float_literals:
    observed = closest_f32_encoding(raw)
    check('independent nearest-even to_f32 raw ' + str(raw), observed == expected_bits)
    certificates.append({'raw': str(raw), 'expected_f32_encoding': f'{expected_bits:08x}', 'independent_integer_rounding_encoding': f'{observed:08x}'})
(OUT / 'to-f32-certificates.json').write_text(json.dumps(certificates, indent=2) + '\n', encoding='utf-8')

ratios = [(140737488355327, 1, 9223372036854710272), (-140737488355328, 1, MIN), (140737488355328, -1, MIN), (MAX, MAX, 65536), (MIN, MIN, 65536), (MAX, MIN, -65535), (MIN, MAX, -65536)]
ratio_certs = []
for numerator, denominator, expected_raw in ratios:
    fraction = Fraction(numerator, denominator) * 65536
    # truncation certificate based on rational intervals, not typed fixed arithmetic
    valid = (expected_raw <= fraction < expected_raw + 1) if fraction >= 0 else (expected_raw - 1 < fraction <= expected_raw)
    check('independent ratio interval ' + str((numerator, denominator)), valid and MIN <= expected_raw <= MAX)
    ratio_certs.append({'numerator': str(numerator), 'denominator': str(denominator), 'expected_raw': str(expected_raw), 'rational_numerator': str(fraction.numerator), 'rational_denominator': str(fraction.denominator), 'truncation_interval_verified': valid})
for numerator, denominator in [(140737488355328, 1), (-140737488355329, 1), (-140737488355328, -1)]:
    fraction = Fraction(numerator, denominator) * 65536
    check('ratio must reject final range ' + str((numerator, denominator)), fraction <= MIN - 1 or fraction >= MAX + 1)
(OUT / 'ratio-certificates.json').write_text(json.dumps(ratio_certs, indent=2) + '\n', encoding='utf-8')
report = {'kind': 'independent raw/artifact/source and mathematical-contract review; no Rust execution', 'passed': all(record['passed'] for record in checks), 'checks': checks, 'semantic_defects_found': [], 'scope': 'public pure-Rust Fixed64 values and profile semantics; native trap/performance/consumers remain unverified'}
(OUT / 'audit.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print(json.dumps({'checks': len(checks), 'failed': [r for r in checks if not r['passed']]}, ensure_ascii=False))
assert report['passed']
