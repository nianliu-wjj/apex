import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const pkg = resolve(process.argv[2]);
assert.equal(require(resolve(pkg, 'package.json')).version, '5.0.1');
const { createTimeline } = require(resolve(pkg, 'dist/modules/index.cjs'));
const { parseTimelinePosition } = require(resolve(pkg, 'dist/modules/timeline/position.cjs'));
const timeline = createTimeline({ autoplay: false });
const cases = [
  ['hex-zero', '0x0000'],
  ['binary-leading-zero', '0b00001'],
  ['octal-leading-zero', '0o00107'],
  ['hex-tie-even-down', '0x20000000000001'],
  ['hex-tie-odd-up', '0x20000000000003'],
  ['hex-exact', '0x20000000000002'],
  ['hex-beyond-u64', '0x100000000000000001'],
  ['hex-beyond-u128', `0x1${'0'.repeat(33)}`],
  ['binary-beyond-u128', `0b1${'0'.repeat(140)}`],
  ['octal-beyond-u128', `0o1${'0'.repeat(45)}`],
  ['hex-wide-even-tie', '0x10000000000000800000000000000000000'],
  ['hex-wide-sticky-up', '0x10000000000000800000000000000000001'],
  ['hex-wide-odd-tie', '0x10000000000001800000000000000000000'],
  ['binary-wide-even-tie', `0b1${'0'.repeat(52)}1${'0'.repeat(80)}`],
  ['binary-wide-sticky-up', `0b1${'0'.repeat(52)}1${'0'.repeat(79)}1`],
  ['binary-wide-odd-tie', `0b1${'0'.repeat(51)}11${'0'.repeat(80)}`],
  ['binary-maximum-finite', `0b${'1'.repeat(53)}${'0'.repeat(971)}`],
  ['binary-below-overflow-tie', `0b${'1'.repeat(53)}0${'1'.repeat(970)}`],
  ['binary-overflow-tie', `0b${'1'.repeat(54)}${'0'.repeat(970)}`],
  ['binary-overflow', `0b1${'0'.repeat(1024)}`],
  ['hex-overflow', `0x1${'0'.repeat(256)}`],
  ['tiny-subnormal', '5e-324'],
  ['negative-tiny-subnormal', '-5e-324'],
  ['tiny-normal', '1e-300'],
  ['finite-round-overflow', '1e303'],
  ['negative-finite-round-overflow', '-1e303'],
  ['maximum-finite', '1.7976931348623157e308'],
  ['genuine-infinity', '1e309'],
];
for (const [name, expression] of cases) {
  console.log([name, expression, Number(expression), parseTimelinePosition(timeline, expression)].join('\t'));
}
