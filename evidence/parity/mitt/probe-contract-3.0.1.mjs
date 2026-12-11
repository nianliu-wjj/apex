import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const pkg = resolve(process.argv[2]);
assert.equal(require(resolve(pkg, 'package.json')).version, '3.0.1');
const frozen = JSON.parse(readFileSync(new URL('release-3.0.1.json', import.meta.url), 'utf8'));
assert.equal(createHash('sha256').update(readFileSync(resolve(pkg, 'dist/mitt.js'))).digest('hex'), frozen.package_files_sha256['dist/mitt.js']);
const mitt = require(resolve(pkg, 'dist/mitt.js'));
const trace = [];
const encode = (value) => value === undefined ? 'undefined' : value === null ? 'null' : JSON.stringify(value);

{
  const bus = mitt();
  bus.on('value', function (value) { trace.push(`exact:${arguments.length}:${encode(value)}`); });
  bus.on('*', function (type, value) { trace.push(`wild:${arguments.length}:${type}:${encode(value)}`); });
  bus.emit('value');
  for (const value of [undefined, null, 0, false, '']) bus.emit('value', value);
}
{
  const bus = mitt();
  const calls = ['before'];
  const callback = () => { calls.push('first'); return Promise.resolve(42); };
  assert.equal(bus.on('sync', callback), undefined);
  bus.on('sync', () => { calls.push('second'); return 99; });
  assert.equal(bus.emit('sync'), undefined);
  calls.push('after');
  trace.push(`sync:${calls.join('|')}`);
  assert.equal(bus.off('sync', callback), undefined);
}
{
  const all = new Map();
  const bus = mitt(all);
  const calls = [];
  bus.on('clear', () => { calls.push('first'); all.clear(); });
  bus.on('clear', () => calls.push('pending'));
  bus.on('*', () => calls.push('wild'));
  bus.emit('clear');
  trace.push(`clear-exact:${calls.join('|')}:${all.size}`);
}
{
  const bus = mitt();
  const calls = [];
  const pending = (_, value) => calls.push(`pending:${value}`);
  const late = (_, value) => calls.push(`late:${value}`);
  bus.on('*', (_, value) => {
    calls.push(`edit:${value}`);
    if (value === 'outer') { bus.off('*', pending); bus.on('*', late); bus.emit('tick', 'inner'); }
  });
  bus.on('*', pending);
  bus.emit('tick', 'outer');
  bus.emit('tick', 'next');
  trace.push(`wild-reentry:${calls.join('|')}`);
}
{
  const bus = mitt();
  const calls = [];
  bus.on('replace', () => { calls.push('first'); bus.off('replace'); bus.emit('replace'); });
  bus.on('replace', () => calls.push('pending'));
  bus.emit('replace');
  trace.push(`replace-exact:${calls.join('|')}:${bus.all.get('replace').length}`);
}
{
  const all = new Map();
  const bus = mitt(all);
  const calls = [];
  bus.on('identity', () => calls.push('captured'));
  bus.all = new Map([['identity', [() => calls.push('exposed')]]]);
  const { on, off, emit } = bus;
  on('identity', () => calls.push('extracted'));
  emit('identity');
  off('absent');
  trace.push(`all-reassign:${bus.all !== all}:${calls.join('|')}:${all.get('identity').length}/${bus.all.get('identity').length}`);
}
{
  const bus = mitt();
  const calls = [];
  const list = [() => calls.push('first'), () => calls.push('deleted'), () => calls.push('last')];
  delete list[1];
  bus.all.set('sparse', list);
  bus.emit('sparse');
  trace.push(`sparse-list:${calls.join('|')}:${list.length}`);
}
{
  const bus = mitt();
  const calls = [];
  bus.on('*', function (...args) { calls.push(`${args.length}/${args.map(encode).join('/')}`); });
  bus.emit('*', 'payload');
  trace.push(`manual-star:${calls.join('|')}`);
}
const actual = trace.join('\n') + '\n';
const expected = readFileSync(new URL('contract-3.0.1.txt', import.meta.url), 'utf8');
assert.equal(actual, expected.replaceAll('\r\n', '\n'));
process.stdout.write(actual);
