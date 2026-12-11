import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const pkg = resolve(process.argv[2]);
assert.equal(require(resolve(pkg, 'package.json')).version, '5.6.1');
assert.equal(require(createRequire(resolve(pkg, 'index.cjs')).resolve('vue/package.json')).version, '3.5.34');
const { createRouter, createMemoryHistory, NavigationFailureType, isNavigationFailure } =
  require(resolve(pkg, 'index.cjs'));
const component = {};
const router = createRouter({
  history: createMemoryHistory(), strict: true, sensitive: true,
  routes: [
    { path: '/', name: 'home', component },
    { path: '/account/:id', alias: '/profile/:id', name: 'account', component },
    { path: '/archive/:id', name: 'archive', component },
    { path: '/documents/:folder', name: 'documents', component, children: [
      { path: 'page/:id', alias: '/entry/:folder/:id', name: 'page', component },
    ] },
    { path: '/teams/:folder', alias: ['/groups/:folder', '/squads/:folder/', '/double/:folder//'], name: 'team', component, children: [
      { path: 'work/:id', alias: ['todo/:id', '/tasks/:folder/:id'], name: 'work', component, children: [
        { path: 'audit', alias: 'changes', name: 'audit', component },
      ] },
      { path: '', alias: 'overview', name: 'summary', component },
      { path: '/direct/:folder', alias: 'direct', name: 'direct', component },
      { path: '/groups/:folder/todo/:id', name: 'shadow', component },
    ] },
  ],
});
await router.push('/');
const steps = readFileSync(new URL('record-steps.tsv', import.meta.url), 'utf8');
for (const line of steps.trimEnd().split(/\r?\n/u)) {
  const [operation, input] = line.split('\t');
  let failure;
  if (operation === 'push') {
    failure = await router.push(input);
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
  const { name, params, fullPath, matched } = router.currentRoute.value;
  assert.ok(name && matched.length > 0, `Missing record: ${line}`);
  const quoted = [fullPath, params.id ?? '', params.folder ?? ''].map(value => JSON.stringify(value));
  console.log([operation, failure ? 'duplicated' : 'ok', name, ...quoted, matched.length].join('\t'));
}
