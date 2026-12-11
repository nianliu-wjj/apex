import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(resolve(process.argv[2], 'index.cjs'));
assert.equal(require('./package.json').version, '5.7.0');
assert.equal(require('vue/package.json').version, '3.5.34');
const { createRouter, createMemoryHistory, isNavigationFailure } = require('./index.cjs');
const component = {};
const record = (path, name, alias, children = [], revision) => ({
  path, name, ...(alias === undefined ? {} : { alias }), children, component, meta: revision ? { revision } : {},
});
function fixture(kind) {
  switch (kind) {
    case 'root-old': return record('/old', 'change', '/old-alias', [record('leaf', 'leaf', 'entry')]);
    case 'root-new': return record('/new', 'change', '/new-alias', [record('leaf', 'leaf', 'entry')]);
    case 'dynamic-child': return record('new', 'child', 'alias-new', [record('part', 'part')]);
    case 'default-child': return record('', 'overview', 'overview');
    case 'rank-second': return record('/rank/:key', 'second');
    case 'nameless': return record('/loose', undefined, '/loose-alias');
    case 'duplicates': return record('/duplicates', 'duplicates', undefined, [
      record('first', 'shared', undefined, [record('deep', 'deep')]),
      record('last', 'shared', 'second'),
    ]);
    case 'fallback-root': return record('/orphan', 'orphan');
    case 'same-old': return record('/same', 'same', '/s', [], 'old');
    case 'same-new': return record('/same', 'same', '/s', [], 'new');
    case 'relative-root': return record('relative', 'invalid');
    default: throw new Error(`Unknown fixture ${kind}`);
  }
}
const router = createRouter({
  strict: true, sensitive: true, history: createMemoryHistory(),
  routes: [
    record('/', 'home'),
    record('/p', 'parent', '/a', [record('legacy', 'legacy', 'old')]),
    record('/rank/:id', 'first'),
  ],
});
const handles = new Map();
assert.equal(await router.push('/'), undefined);
async function pop(direction) {
  await new Promise(resolve => {
    const off = router.afterEach(() => { off(); resolve(); });
    router[direction]();
  });
}
for (const line of readFileSync(new URL('dynamic-steps.tsv', import.meta.url), 'utf8').trimEnd().split(/\r?\n/u)) {
  const [op, arg, kind, parent] = line.split('\t');
  let outcome = '-';
  if (op === 'add') {
    try {
      handles.set(arg, parent === '-' ? router.addRoute(fixture(kind)) : router.addRoute(parent, fixture(kind)));
      outcome = 'added';
    } catch (error) {
      assert.equal(kind, 'relative-root');
      assert.match(error.message, /Invalid path/u);
      outcome = 'invalid';
    }
  } else if (op === 'push') {
    const failure = await router.push(arg);
    assert.equal(failure === undefined || isNavigationFailure(failure, 16), true, line);
    outcome = failure === undefined ? 'committed' : 'duplicate';
  } else if (op === 'missing') {
    assert.equal(router.resolve(arg).matched.length, 0, line);
    outcome = 'unmatched';
  } else if (op === 'remove-handle') {
    assert.equal(handles.has(arg), true, line);
    handles.get(arg)();
    outcome = 'removed';
  } else if (op === 'remove-name') {
    router.removeRoute(arg);
    outcome = 'removed';
  } else if (op === 'clear') {
    router.clearRoutes();
    outcome = 'cleared';
  } else if (op === 'has') {
    outcome = Number(router.hasRoute(arg));
  } else if (op === 'back' || op === 'forward') {
    await pop(op);
    outcome = 'restored';
  } else {
    throw new Error(`Unknown operation ${op}`);
  }
  const current = router.currentRoute.value;
  const records = router.getRoutes().map(r => [r.path, r.name ?? '-', r.aliasOf?.path ?? '-'].join('|')).join(';');
  console.log([line, outcome, current.fullPath, current.matched.map(r => r.name ?? '-').join('|') || '-',
    current.meta.revision ?? '-', records || '-'].join('\t'));
}
