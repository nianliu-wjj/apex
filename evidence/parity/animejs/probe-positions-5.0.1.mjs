import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const pkg = resolve(process.argv[2]);
assert.equal(require(resolve(pkg, 'package.json')).version, '5.0.1');
const { createTimeline } = require(resolve(pkg, 'dist/modules/index.cjs'));
let timeline = createTimeline({ autoplay: false });
const steps = readFileSync(new URL('positions-5.0.1-steps.tsv', import.meta.url), 'utf8');
for (const line of steps.trimEnd().split(/\r?\n/u)) {
  const [op, position, time] = line.split('\t');
  switch (op) {
    case 'reset': timeline = createTimeline({ autoplay: false }); break;
    case 'add':
    case 'add_default': {
      const target = { x: 0 };
      timeline.add(target, { x: [0, 10], duration: Number(time), ease: 'linear' },
        op === 'add_default' ? undefined : position);
      const offset = timeline._tail._offset;
      const duration = timeline.duration;
      const childDuration = timeline._tail._duration;
      timeline.seek(0, true);
      const startValue = target.x;
      timeline.seek(2.5, true);
      console.log([offset, duration, childDuration, startValue, target.x].join('\t'));
      break;
    }
    case 'label': timeline.label(position, time); break;
    case 'label_empty': timeline.label(position, ''); break;
    case 'label_default': timeline.label(position); break;
    case 'stretch': timeline.stretch(timeline.duration * Number(position)); break;
    case 'stretch_absolute': timeline.stretch(Number(position)); break;
    default: assert.fail(`Unknown operation: ${op}`);
  }
}
