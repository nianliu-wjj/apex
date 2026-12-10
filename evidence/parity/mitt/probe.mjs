import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const url = pathToFileURL(process.argv[2]);
assert.equal(createHash('sha256').update(readFileSync(url)).digest('hex'),
  '1536a2dd71d64785d811076beee6d970583ca555dd34ce839face641a200054b');
const { default: mitt } = await import(url);
const trace = [];
const log = (label) => (value) => trace.push(`${label}:${value}`);
const first = Symbol('same');
const second = Symbol('same');
const name = (key) => key === first ? 'symbol#1' : key === second ? 'symbol#2' : key;
const wild = (label) => (key, value) => trace.push(`${label}:${name(key)}:${value}`);

const all = new Map([['Ready', [log('seed')]]]);
const { all: exposed, on, off, emit } = mitt(all);
const peer = mitt(all);
assert.equal(all, exposed);
const dup = log('dup');
on('Ready', dup);
on('Ready', dup);
for (const [key, label] of [['ready', 'case'], ['constructor', 'ctor'], [first, 's1'], [second, 's2']]) {
  on(key, log(label));
}
const observer = wild('wild');
on('*', observer);
on('*', observer);
off('*', observer);
emit('Ready', 'one');
off('Ready', log('never'));
off('absent');
off('Ready', dup);
peer.emit('Ready', 'two');
emit('ready', 'case');
emit('constructor');
emit(first, 'first');
emit(second, 'second');
const old = all.get('Ready');
off('Ready');
assert.notEqual(old, all.get('Ready'));
trace.push(`lists:${old.length}/${all.get('Ready').length}`);
trace.push(`keys:${[...all.keys()].map(name).join('|')}`);
all.get('Ready').push(log('external'));
peer.emit('Ready', 'map');
all.clear();
emit('Ready', 'not delivered');
trace.push(`cleared:${all.size}`);

const pending = log('pending');
const before = wild('before');
const survivor = wild('survivor');
const after = (key, value) => {
  wild('after')(key, value);
  if (value === 'outer') {
    off('*', survivor);
    on('*', wild('added'));
  }
};
on('tick', (value) => {
  log('edit')(value);
  if (value === 'outer') {
    off('tick', pending);
    on('tick', log('late'));
    off('*', before);
    on('*', after);
    on('*', survivor);
    emit('tick', 'nested');
  }
});
on('tick', pending);
on('*', before);
emit('tick', 'outer');
emit('tick', 'next');
off('*');
emit('unobserved');
all.clear();

const fault = new Error('same object');
const fail = (label) => () => { trace.push(label); throw fault; };
on('fault', fail('exact-fault'));
on('fault', log('never'));
on('*', wild('never'));
assert.throws(() => emit('fault'), (error) => error === fault);
trace.push('caught:exact');
all.clear();
on('fault', log('exact-before-wildcard-error'));
on('*', fail('wildcard-fault'));
on('*', wild('never'));
assert.throws(() => emit('fault', 'x'), (error) => error === fault);
trace.push('caught:wildcard');

// Check the same object reaches both phases, without cloning or scheduling.
all.clear();
const payload = { value: 0 };
on('object', (object) => { assert.equal(object, payload); object.value += 1; });
on('*', (key, object) => { assert.equal(key, 'object'); assert.equal(object, payload); trace.push(`object:${object.value}`); });
emit('object', payload);
process.stdout.write(trace.join('\n') + '\n');
