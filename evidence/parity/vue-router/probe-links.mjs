import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const pkg = resolve(process.argv[2]);
const require = createRequire(resolve(pkg, 'index.cjs'));
assert.equal(require('./package.json').version, '5.6.1');
assert.equal(require('vue/package.json').version, '3.5.34');
const { createRouter, createMemoryHistory, RouterLink } = require('./index.cjs');
const { createSSRApp, h } = require('vue');
const { renderToString } = require('vue/server-renderer');
const component = {};
const router = createRouter({
  history: createMemoryHistory(),
  routes: [
    { path: '/', component },
    { path: '/docs/:folder', alias: '/manual/:folder', component, children: [
      { path: '', alias: 'intro', component },
      { path: 'topics/:id', alias: 'read/:id', component },
      { path: '/reader/:folder/:id', alias: 'article/:id', component },
    ] },
    { path: '/docs/:folder/single', component },
    { path: '/legacy/:folder', redirect: '/docs/a' },
    { path: '/strict', alias: '/Strict', strict: true, sensitive: true, component },
    { path: '/strict', strict: false, sensitive: false, component },
    { path: '/root', alias: '/r', component, children: [
      { path: '/root', alias: 'default', sensitive: true, component },
      { path: '', alias: 'summary', sensitive: false, component },
    ] },
  ],
});
await router.push('/');
let previous = '/';
for (const line of readFileSync(new URL('link-steps.tsv', import.meta.url), 'utf8').trimEnd().split(/\r?\n/u)) {
  const [current, to] = line.split('\t');
  if (current !== previous) {
    assert.equal(await router.push(current), undefined, current);
    previous = current;
  }
  const app = createSSRApp({ render: () => h(RouterLink, { to }, () => 'link') });
  app.use(router);
  const link = await renderToString(app);
  assert.match(link, /^<a .*?>link<\/a>$/u);
  const classes = link.match(/\bclass="([^"]*)"/u)?.[1].split(' ') ?? [];
  const aria = link.match(/\baria-current="([^"]*)"/u)?.[1] ?? '-';
  console.log([line, Number(classes.includes('router-link-active')), Number(classes.includes('router-link-exact-active')), aria].join('\t'));
}
