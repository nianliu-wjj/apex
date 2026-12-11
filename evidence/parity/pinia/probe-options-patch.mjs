import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const load = createRequire(resolve(process.argv[2], 'package.json'));
const { createPinia, defineStore } = load('pinia');
const { nextTick } = load('vue');

const useStore = defineStore('patch-parity', {
  state: () => ({
    count: 1,
    prefs: { font: 14, items: [1, 2], tags: new Set(['rust']), theme: 'dark' },
  }),
});
const store = useStore(createPinia());

function render(value) {
  if (Array.isArray(value)) return `[${value.map(render).join(',')}]`;
  if (value instanceof Set) return `<${[...value].sort().join(',')}>`;
  if (value && typeof value === 'object') {
    return `{${Object.keys(value).sort().map(key => `${key}=${render(value[key])}`).join(',')}}`;
  }
  return String(value);
}

const events = [];
for (const flush of ['sync', 'post']) {
  store.$subscribe((mutation, state) => {
    events.push(`${flush}:${mutation.type}:${render(state)}`);
  }, { flush });
}

const steps = [
  ['initial', () => {}],
  ['object', () => store.$patch({
    count: 5, extra: 9, remove: 0,
    prefs: { font: 16, items: [99], tags: new Set(['ui']) },
  })],
  ['function', () => store.$patch(state => {
    state.count++;
    delete state.remove;
    delete state.prefs.theme;
    state.prefs.tags.add('native');
  })],
  ['reset', () => store.$reset()],
  ['empty-object', () => store.$patch({})],
  ['empty-function', () => store.$patch(() => {})],
];
console.log('step\tstate\tnotifications');
for (const [label, run] of steps) {
  run();
  await nextTick();
  console.log(`${label}\t${render(store.$state)}\t${events.splice(0).join('|') || '-'}`);
}
