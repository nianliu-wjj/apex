import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const load = createRequire(resolve(process.argv[2], 'package.json'));
assert.equal(load('pinia/package.json').version, '4.1.0');
assert.equal(load('vue/package.json').version, '3.5.34');
const { createPinia, defineStore } = load('pinia');
const { effectScope } = load('vue');
const events = [];
const gates = new Map();
const useStore = defineStore('actions', {
  state: () => ({ count: 1 }),
  actions: {
    add(n) {
      events.push(`body:add:${n}`);
      return this.count += n;
    },
    fail(reason) {
      events.push(`body:fail:${reason}`);
      throw Error(reason);
    },
    twice(n) {
      events.push(`body:twice:${n}`);
      this.add(n);
      return this.add(n);
    },
    async wait(n) {
      events.push(`body:wait:${n}`);
      await gates.get(n);
      events.push(`resume:wait:${n}`);
      if (n < 0) throw Error(`negative:${n}`);
      return this.count += n;
    },
  },
});
const store = useStore(createPinia());
const listener = label => ({ name, args, store: current, after, onError }) => {
  events.push(`${label}:before:${name}:${args.join(',')}:${current.$id}:${current.count}`);
  const succeeded = value => events.push(`${label}:after:${name}:${value}`);
  const failed = error => events.push(`${label}:error:${name}:${error.message}`);
  after(succeeded);
  after(succeeded);
  onError(failed);
  onError(failed);
};
const scope = effectScope();
let stop;
scope.run(() => {
  store.$onAction(listener('scoped'));
  const detached = listener('detached');
  stop = store.$onAction(detached, true);
  store.$onAction(detached, true);
});
function record(step, result = '-') {
  console.log([step, store.count, result, events.splice(0).join('|') || '-'].join('\t'));
}
function caught(run) {
  try {
    return `ok:${run()}`;
  } catch (error) {
    return `err:${error.message}`;
  }
}
console.log('step\tcount\tresult\tevents');
record('success', caught(() => store.add(2)));
record('error', caught(() => store.fail('blocked')));
record('nested', caught(() => store.twice(1)));
const [success, error] = [4, -3].map(value => {
  const { promise, resolve } = Promise.withResolvers();
  gates.set(value, promise);
  return {
    resolve,
    result: store.wait(value).then(result => `ok:${result}`, error => `err:${error.message}`),
  };
});
record('start-two');
scope.stop();
record('after-scope', caught(() => store.add(1)));
stop();
stop();
error.resolve();
record('finish-error', await error.result);
success.resolve();
record('finish-success', await success.result);
record('after-unsubscribe', caught(() => store.add(0)));

const late = () => events.push('late');
let removeLater;
store.$onAction(() => {
  events.push('first');
  removeLater();
  store.$onAction(late);
});
removeLater = store.$onAction(() => events.push('removed'));
record('mutate-subscribers', caught(() => store.add(0)));
