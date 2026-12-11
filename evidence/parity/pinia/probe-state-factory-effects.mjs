import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const mode = process.argv[3] ?? 'production';
assert.ok(['production', 'development'].includes(mode));
process.env.NODE_ENV = mode;
const packageRoot = resolve(process.argv[2]);
const repositoryRoot = fileURLToPath(new URL('../../../', import.meta.url));
const load = createRequire(resolve(packageRoot, 'package.json'));
const archive = readFileSync(resolve(repositoryRoot, 'target/reference/latest-2026-12-11/ecosystem/pinia-4.1.0.tgz'));
assert.equal(createHash('sha256').update(archive).digest('hex'), '477f623ece3d61e452f091618917cbdcf0a97851b0954181fbd1964181745204');
assert.equal(`sha512-${createHash('sha512').update(archive).digest('base64')}`, 'sha512-+5/HMuVjYQfKlCD5xQ7zfXn1xUzYFEa7pd0DQK5SaMfZCaFRTHlaH/c02N1FoGOdlzSiwf5EOPgJx//1QDw6gw==');
assert.equal(load('pinia/package.json').version, '4.1.0');
assert.equal(load('vue/package.json').version, '3.5.34');
assert.equal(createHash('sha256').update(readFileSync(resolve(packageRoot, 'node_modules/pinia/dist/pinia.js'))).digest('hex'), 'fdce9619cce623739fa4186419bebb45b7f80fa6b3d8244f06eef1b46be588f0');
const { createPinia, defineStore } = load('pinia');
const { nextTick } = load('vue');
const render = (value) => value && typeof value === 'object'
  ? `{${Object.keys(value).sort().map(key => `${key}=${render(value[key])}`).join(',')}}`
  : String(value);
const lines = ['step\tcalls\tstate\tnotifications\treads'];
const subscribe = (store) => {
  const events = [];
  store.$subscribe((mutation, state) => events.push(`${mutation.type}:${render(state)}`), { flush: 'sync', detached: true });
  return events;
};
const record = async (label, calls, store, events, reads) => {
  await nextTick();
  lines.push(`${label}\t${calls}\t${render(store.$state)}\t${events.splice(0).join('|') || '-'}\t${reads.splice(0).join('|') || '-'}`);
};

{
  let calls = 0;
  let fail = false;
  let store;
  const reads = [];
  const fault = new Error('after-write');
  const useStore = defineStore('factory-effects', {
    state() {
      const invocation = ++calls;
      if (store) {
        reads.push(`${invocation}:before:${store.$state.count}`);
        store.$patch({ count: invocation * 100, during: invocation });
        reads.push(`${invocation}:after:${store.$state.count}`);
      }
      if (fail) throw fault;
      return { count: invocation, prefs: { base: invocation } };
    },
  });
  store = useStore(createPinia());
  const events = subscribe(store);
  await record('write-first', calls, store, events, reads);
  store.$reset();
  await record('write-reset', calls, store, events, reads);
  fail = true;
  assert.throws(() => store.$reset(), error => error === fault);
  await record('write-error', calls, store, events, reads);
  fail = false;
  store.$reset();
  await record('write-recovery', calls, store, events, reads);
}
{
  let calls = 0;
  let nested = false;
  let store;
  const reads = [];
  const useStore = defineStore('factory-reentry', {
    state() {
      const invocation = ++calls;
      if (store) {
        reads.push(`${invocation}:before:${store.$state.count}`);
        if (invocation === 2 && !nested) {
          nested = true;
          store.$reset();
          nested = false;
          reads.push(`${invocation}:after:${store.$state.count}`);
        }
      }
      return { count: invocation };
    },
  });
  store = useStore(createPinia());
  const events = subscribe(store);
  await record('reentry-first', calls, store, events, reads);
  store.$reset();
  await record('reentry-reset', calls, store, events, reads);
  store.$reset();
  await record('reentry-next', calls, store, events, reads);
}

const actual = lines.join('\n') + '\n';
const expected = readFileSync(new URL('state-factory-effects.tsv', import.meta.url), 'utf8');
assert.equal(actual, expected.replaceAll('\r\n', '\n'));
process.stdout.write(actual);
