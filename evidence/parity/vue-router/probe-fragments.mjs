import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const pkg = resolve(process.argv[2]);
assert.equal(require(resolve(pkg, 'package.json')).version, '5.6.1');
const { createRouter, createMemoryHistory, NavigationFailureType, isNavigationFailure } =
  require(resolve(pkg, 'index.cjs'));
const router = createRouter({
  history: createMemoryHistory(),
  strict: true,
  routes: [
    { path: '/', component: {} },
    { path: '/docs', component: {} },
    { path: '/docs/', component: {} },
    { path: '/docs/chapter', component: {} },
    { path: '/docs/section', component: {} },
    { path: '/docs/section/../chapter', component: {} },
    { path: '/up', component: {} },
    { path: '/redirect', redirect: '/docs?q=explicit#here' },
    { path: '/plain', redirect: '/docs' },
    { path: '/hash-only', redirect: '/docs#new%20anchor' },
    { path: '/query-only', redirect: '/docs?q=new%20query' },
    { path: '/bare-query', redirect: '/docs?' },
    { path: '/bare-hash', redirect: '/docs#' },
    { path: '/chain', redirect: '/plain' },
    { path: '/elsewhere/relative', redirect: 'section' },
    { path: '/hash-relative', redirect: '#relative%20anchor' },
  ],
});
await router.push('/');
const steps = readFileSync(new URL('fragment-steps.tsv', import.meta.url), 'utf8');
for (const line of steps.trimEnd().split(/\r?\n/u)) {
  const [operation, target] = line.split('\t');
  let failure;
  if (operation === 'push') {
    failure = await router.push(target);
  } else {
    assert.ok(operation === 'back' || operation === 'forward');
    failure = await new Promise((done) => {
      const stop = router.afterEach((_to, _from, error) => {
        stop();
        done(error);
      });
      router[operation]();
    });
  }
  if (failure) assert.ok(isNavigationFailure(failure, NavigationFailureType.duplicated), failure);
  const { path, fullPath, hash, query, matched } = router.currentRoute.value;
  const q = Array.isArray(query.q) ? query.q[0] : query.q;
  const quoted = [path, fullPath, hash, q ?? ''].map((value) => JSON.stringify(value));
  console.log([operation, failure ? 'duplicated' : 'ok', ...quoted, matched.length].join('\t'));
}
