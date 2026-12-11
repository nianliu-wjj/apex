import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const pkg = resolve(process.argv[2]);
assert.equal(require(resolve(pkg, 'package.json')).version, '5.6.1');
assert.equal(require(createRequire(resolve(pkg, 'index.cjs')).resolve('vue/package.json')).version, '3.5.34');
const { createRouter, createMemoryHistory } = require(resolve(pkg, 'index.cjs'));
const component = {};
function router(options) {
  return createRouter({ history: createMemoryHistory(), ...options, routes: [
    { path: '/', name: 'home', component },
    { path: '/Docs', name: 'docs', alias: '/Guide', component },
    { path: '/Teams/', name: 'teams', component },
    { path: '/Account/:id', name: 'account', component, children: [
      { path: 'Edit', name: 'edit', component },
    ] },
    { path: '/Release/:tag([a-z0-9-]+)', name: 'release', component },
    { path: '/Choice/:mode(show|hide)', name: 'choice', component },
    { path: '/Entry/:id', name: 'entry', component },
    { path: '/Entry/fixed', name: 'fixed', component },
    { path: '/Middle//Tail', name: 'middle', component },
    { path: '/Choose', name: 'bare', component },
    { path: '/Choose/', name: 'slash', component },
    { path: '/Café', name: 'accent', component },
    { path: '/Σ', name: 'sigma', component },
    { path: '/K', name: 'ascii', component },
    { path: '/ß', name: 'sharp', component },
    { path: '/𐐀', name: 'astral', component },
    { path: '/Policy/', name: 'policy', component, strict: true, alias: '/PolicyAlias/' },
    { path: '/Loose/', name: 'loose', component, strict: false, sensitive: false, alias: '/Lax/', children: [
      { path: 'Child', name: 'child', component },
    ] },
    { path: '/Internal/:mode(on|off)', name: 'internal', component, sensitive: true, alias: '/Ops/:mode(on|off)' },
    { path: '/Workspace', name: 'workspace', component, strict: true, sensitive: true, children: [
      { path: 'Browse', name: 'browse', component },
      { path: 'Exact', name: 'strict-child', component, strict: true, sensitive: true },
    ] },
    { path: '/Rank', name: 'rank-loose', component },
    { path: '/Rank', name: 'rank-sensitive', component, sensitive: true },
    { path: '/Rank', name: 'rank-strict', component, strict: true },
    { path: '/Multi/Rank', name: 'multi-strict', component, strict: true },
    { path: '/Multi/Rank', name: 'multi-sensitive', component, sensitive: true },
  ] });
}
const routers = {
  default: router({}), strict: router({ strict: true }), sensitive: router({ sensitive: true }),
  exact: router({ strict: true, sensitive: true }),
};
const steps = readFileSync(new URL('matching-steps.tsv', import.meta.url), 'utf8');
for (const line of steps.trimEnd().split(/\r?\n/u)) {
  const [mode, input] = line.split('\t');
  const { name, params, fullPath, matched } = routers[mode].resolve(input);
  console.log([mode, JSON.stringify(fullPath), name ?? '-',
    JSON.stringify(params.id ?? params.tag ?? params.mode ?? ''), matched.length].join('\t'));
}
