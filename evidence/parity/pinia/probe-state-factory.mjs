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
for (const [file, hash] of [
  ['package.json', 'd5b19d44d6f441bee7b58cdfedf8349be23213d7420e47f0b35b44eae1785f4b'],
  ['dist/pinia.js', 'fdce9619cce623739fa4186419bebb45b7f80fa6b3d8244f06eef1b46be588f0'],
  ['dist/pinia.d.ts', 'f3f9e8ef50eae6effc00fb17d849b5a06b5d681b9b5268bb2398b1854482ecac'],
]) {
  assert.equal(createHash('sha256').update(readFileSync(resolve(packageRoot, 'node_modules/pinia', file))).digest('hex'), hash, file);
}
const { createPinia, defineStore, storeToRefs } = load('pinia');
const { nextTick, toRaw } = load('vue');
const lines = ['step\tcalls\tstate\tnotifications\tdetail'];
const render = (value) => {
  if (Array.isArray(value)) return `[${value.map(render).join(',')}]`;
  if (value instanceof Set) return `<${[...value].sort().map(render).join(',')}>`;
  if (value && typeof value === 'object') return `{${Object.keys(value).sort().map(key => `${key}=${render(value[key])}`).join(',')}}`;
  return value === undefined ? 'undefined' : String(value);
};
const subscribe = (store) => {
  const events = [];
  store.$subscribe((mutation, state) => events.push(`${mutation.type}:${render(state)}`), { flush: 'sync', detached: true });
  return events;
};
const record = async (label, calls, store, events, detail = '-') => {
  await nextTick();
  lines.push(`${label}\t${calls()}\t${render(store.$state)}\t${events.splice(0).join('|') || '-'}\t${detail}`);
};

{
  let calls = 0;
  let store;
  const useStore = defineStore('dynamic', {
    state() {
      assert.equal(this, undefined);
      ++calls;
      if (store) assert.equal(store.$state.count, calls - 1);
      return {
        count: calls,
        prefs: { items: [calls], theme: `theme-${calls}` },
        ...(calls === 1 ? { firstOnly: 10 } : {}),
        ...(calls === 3 ? { later: 30 } : {}),
      };
    },
  });
  assert.equal(calls, 0);
  const pinia = createPinia();
  store = useStore(pinia);
  const state = store.$state;
  const countRef = storeToRefs(store).count;
  const initialPrefs = toRaw(store.$state.prefs);
  const events = subscribe(store);
  await record('first', () => calls, store, events, 'factory-this=undefined');
  assert.equal(useStore(pinia), store);
  await record('same-pinia', () => calls, store, events, 'same-instance=true');
  store.$patch(state => {
    state.extra = 9;
    state.prefs.theme = 'edited';
    state.prefs.nestedExtra = 8;
    delete state.firstOnly;
  });
  await record('edited', () => calls, store, events);
  store.$reset();
  assert.equal(store.$state, state);
  assert.equal(countRef.value, 2);
  assert.notEqual(toRaw(store.$state.prefs), initialPrefs);
  await record('reset-1', () => calls, store, events, 'state-identity=true;held-ref=2;nested-replaced=true');
  store.$reset();
  assert.equal(countRef.value, 3);
  await record('reset-2', () => calls, store, events, 'state-identity=true;held-ref=3');
  const second = useStore(createPinia());
  assert.notEqual(second, store);
  await record('second-pinia', () => calls, second, [], 'same-instance=false');
}
{
  let calls = 0;
  const pinia = createPinia();
  pinia.state.value.seeded = { count: 99, extra: 9, prefs: { local: 8 } };
  const initial = pinia.state.value.seeded;
  const useStore = defineStore('seeded', {
    state: () => ({ count: ++calls, prefs: { fresh: calls }, newField: 7 }),
  });
  const store = useStore(pinia);
  const events = subscribe(store);
  assert.equal(store.$state, initial);
  await record('seeded-first', () => calls, store, events, 'state-identity=true;factory-skipped=true');
  store.$reset();
  assert.equal(store.$state, initial);
  await record('seeded-reset', () => calls, store, events, 'state-identity=true');
}
{
  const useStore = defineStore('no-factory', {});
  const store = useStore(createPinia());
  const events = subscribe(store);
  await record('no-factory-first', () => 0, store, events);
  store.$patch({ extra: 9 });
  await record('no-factory-edited', () => 0, store, events);
  store.$reset();
  await record('no-factory-reset', () => 0, store, events);
}
{
  let calls = 0;
  let fail = false;
  const fault = new Error('factory-fault');
  const useStore = defineStore('reset-error', {
    state() {
      ++calls;
      if (fail) throw fault;
      return { count: calls, prefs: { fresh: calls } };
    },
  });
  const store = useStore(createPinia());
  const state = store.$state;
  const events = subscribe(store);
  await record('error-first', () => calls, store, events);
  fail = true;
  assert.throws(() => store.$reset(), (error) => error === fault);
  assert.equal(store.$state, state);
  await record('error-reset', () => calls, store, events, 'same-error=true;state-identity=true');
  fail = false;
  store.$reset();
  await record('error-recovery', () => calls, store, events);
}
{
  let calls = 0;
  const fault = new Error('first-fault');
  const pinia = createPinia();
  const useStore = defineStore('first-error', { state() { ++calls; throw fault; } });
  assert.throws(() => useStore(pinia), (error) => error === fault);
  assert.equal(pinia._s.has('first-error'), true);
  assert.equal(Object.hasOwn(pinia.state.value, 'first-error'), false);
  const partial = useStore(pinia);
  assert.equal(partial, pinia._s.get('first-error'));
  await record('first-error', () => calls, partial, [], 'same-error=true;registered-partial=true;retry-factory=false');
}
{
  let calls = 0;
  const fault = new Error('seeded-fault');
  const pinia = createPinia();
  pinia.state.value['seeded-error'] = { count: 99, extra: 9 };
  const useStore = defineStore('seeded-error', { state() { ++calls; throw fault; } });
  const store = useStore(pinia);
  const events = subscribe(store);
  await record('seeded-error-first', () => calls, store, events, 'factory-skipped=true');
  assert.throws(() => store.$reset(), (error) => error === fault);
  await record('seeded-error-reset', () => calls, store, events, 'same-error=true');
}
{
  let calls = 0;
  const useStore = defineStore('changing-schema', {
    state() {
      ++calls;
      if (calls === 1) return { firstOnly: 10, prefs: { old: 1 } };
      if (calls === 2) return { later: 20, prefs: { fresh: 2 } };
      return {};
    },
  });
  const store = useStore(createPinia());
  const events = subscribe(store);
  await record('schema-first', () => calls, store, events);
  store.$reset();
  await record('schema-reset', () => calls, store, events, 'omitted-key-preserved=true;nested-replaced=true');
  store.$reset();
  await record('schema-empty', () => calls, store, events, 'empty-factory-still-notifies=true');
}
{
  let calls = 0;
  const pinia = createPinia();
  pinia.state.value['empty-seeded'] = {};
  const useStore = defineStore('empty-seeded', { state: () => ({ count: ++calls }) });
  const store = useStore(pinia);
  const events = subscribe(store);
  await record('empty-seeded-first', () => calls, store, events, 'factory-skipped=true');
  store.$reset();
  await record('empty-seeded-reset', () => calls, store, events);
}

const actual = lines.join('\n') + '\n';
const expected = readFileSync(new URL('state-factory.tsv', import.meta.url), 'utf8');
assert.equal(actual, expected.replaceAll('\r\n', '\n'));
process.stdout.write(actual);
