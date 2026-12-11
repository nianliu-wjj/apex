import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { runInNewContext } from 'node:vm';

const require = createRequire(import.meta.url);
const root = fileURLToPath(new URL('../../../', import.meta.url));
const pkg = resolve(process.argv[2]);
const frozen = JSON.parse(readFileSync(new URL('release-3.0.1.json', import.meta.url), 'utf8'));
const sha256 = (data) => createHash('sha256').update(data).digest('hex');
const rawMetadata = readFileSync(resolve(root, frozen.npm_metadata));
assert.equal(sha256(rawMetadata), frozen.npm_metadata_sha256);
const registryMetadata = JSON.parse(rawMetadata);
const releaseMetadata = registryMetadata.versions[frozen.version];
assert.equal(registryMetadata['dist-tags'].latest, frozen.version);
assert.equal(registryMetadata.time[frozen.version], frozen.published_at);
assert.equal(releaseMetadata.gitHead, frozen.git_head);
assert.equal(releaseMetadata.dist.integrity, frozen.npm_integrity);
assert.equal(releaseMetadata.dist.shasum, frozen.npm_shasum);
const archive = readFileSync(resolve(root, frozen.archive));
assert.equal(sha256(archive), frozen.archive_sha256);
assert.equal(`sha512-${createHash('sha512').update(archive).digest('base64')}`, frozen.npm_integrity);
assert.equal(createHash('sha1').update(archive).digest('hex'), frozen.npm_shasum);
for (const [file, hash] of Object.entries(frozen.package_files_sha256)) {
  assert.equal(sha256(readFileSync(resolve(pkg, file))), hash, file);
}
const metadata = JSON.parse(readFileSync(resolve(pkg, 'package.json'), 'utf8'));
assert.equal(metadata.name, 'mitt');
assert.equal(metadata.version, '3.0.1');
for (const file of ['dist/mitt.js.map', 'dist/mitt.mjs.map', 'dist/mitt.umd.js.map']) {
  const map = JSON.parse(readFileSync(resolve(pkg, file), 'utf8'));
  assert.deepEqual(map.sources, ['../src/index.ts']);
  assert.equal(sha256(map.sourcesContent[0]), frozen.source_map_source_sha256, file);
}

// Reuse the unchanged 38-row harness, replacing only its already-verified source loader.
const legacy = readFileSync(new URL('probe.mjs', import.meta.url), 'utf8');
assert.equal(sha256(legacy), frozen.legacy_harness_sha256);
const expected = readFileSync(new URL('dispatch.txt', import.meta.url), 'utf8');
assert.equal(sha256(expected), frozen.legacy_fixture_sha256);
assert.equal(expected.trimEnd().split(/\r?\n/u).length, 38);
const marker = legacy.indexOf('const trace = [];');
assert.ok(marker >= 0);
const run = new Function('mitt', 'assert', 'process', legacy.slice(marker));
const cjs = require(resolve(pkg, metadata.main));
const esm = (await import(pathToFileURL(resolve(pkg, metadata.module)))).default;
const sandbox = { module: { exports: {} }, exports: {} };
runInNewContext(readFileSync(resolve(pkg, metadata['umd:main']), 'utf8'), sandbox);
for (const [name, factory] of [['CJS', cjs], ['ESM', esm], ['UMD Node branch', sandbox.module.exports]]) {
  let actual = '';
  run(factory, assert, { stdout: { write(value) { actual += value; } } });
  assert.equal(actual.replaceAll('\r\n', '\n'), expected.replaceAll('\r\n', '\n'), name);
}
process.stdout.write(expected);
