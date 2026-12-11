import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const pkg = resolve(process.argv[2]);
assert.equal(require(resolve(pkg, 'package.json')).version, '5.0.1');
const { createTimeline } = require(resolve(pkg, 'dist/modules/index.cjs'));
const timeline = createTimeline({ autoplay: false });
const steps = readFileSync(new URL('timeline-steps.tsv', import.meta.url), 'utf8');
for (const line of steps.trimEnd().split(/\r?\n/u)) {
  const [op, pos, ms] = line.split('\t');
  switch (op) {
    case 'add': {
      timeline.add({ x: 0 }, { x: Number(ms), duration: Number(ms), ease: 'linear' }, pos);
      console.log(`${timeline._tail._offset}\t${timeline.duration}`);
      break;
    }
    case 'label': timeline.label(pos, Number(ms)); break;
    case 'stretch': timeline.stretch(timeline.duration * Number(pos)); break;
    default: assert.fail(`Unknown operation: ${op}`);
  }
}
