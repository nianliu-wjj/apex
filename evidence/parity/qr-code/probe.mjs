// Execute frozen official encoders only; never imports an npm installation.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { resolve } from "node:path";
import vm from "node:vm";

const root = resolve(import.meta.dirname, "../../..");
const here = import.meta.dirname;
const lock = JSON.parse(readFileSync(resolve(here, "source-lock.json"), "utf8"));
assert.equal(lock.version, "1.8.0");
assert.equal(lock.git_commit, "720f62bddb7226106071d4728c292cb1df519ceb");
assert.equal(lock.naive_ui_version, "2.45.3");
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
for (const file of lock.files) {
  const bytes = readFileSync(resolve(root, file.path));
  assert.equal(bytes.length, file.bytes, file.path);
  assert.equal(digest(bytes), file.sha256, file.path);
}
assert.equal(digest(readFileSync(resolve(root, lock.naive_archive))), lock.naive_archive_sha256);
const frozen = name => readFileSync(resolve(root, "target/reference/latest-2026-12-11/qrcodegen", name), "utf8");
const official = vm.runInNewContext(stripTypeScriptTypes(frozen("qrcodegen.ts"), { mode: "transform" }) + "\nqrcodegen", {}, { timeout: 10000 });
const site = vm.runInNewContext(frozen("qrcodegen.js") + "\nqrcodegen", {}, { timeout: 10000 });
const naive = (await import("data:text/javascript;base64," + Buffer.from(frozen("naive-qrcodegen-2.45.3.mjs")).toString("base64"))).default;
const levels = { L: "LOW", M: "MEDIUM", Q: "QUARTILE", H: "HIGH" };
const cases = [];
const add = (id, payload, ecl = "M", min = 1, max = 40, mask = -1, boost = true, kind = "text") => {
  const bytes = kind === "text" ? Buffer.from(payload, "utf8") : Buffer.from(payload);
  if (kind === "text") assert.equal(bytes.toString("utf8"), payload);
  cases.push({ id, kind, hex: bytes.toString("hex"), ecl, min, max, mask, boost });
};
for (const [label, text] of [["empty", ""], ["numeric", "01234567890123456789"], ["alphanumeric", "APEX QR 2026"], ["url", "https://apex.dev"], ["unicode", "Apex 中文 👩‍💻"], ["nul", "A\0B"], ["combining", "e\u0301"]]) {
  for (const ecl of Object.keys(levels)) add(`${label}-${ecl}`, text, ecl);
}
for (let version = 1; version <= 40; version++) add(`version-${version}`, `APEX V${version}`, Object.keys(levels)[(version - 1) % 4], version, version, -1, false);
for (let mask = 0; mask <= 7; mask++) add(`mask-${mask}`, "MASK CONTROL 2026", "Q", 5, 5, mask, false);
for (const boost of [false, true]) for (const ecl of Object.keys(levels)) add(`boost-${ecl}-${boost}`, "APEX", ecl, 1, 1, -1, boost);
for (const ecl of Object.keys(levels)) add(`binary-${ecl}`, Array.from({ length: 256 }, (_, index) => index), ecl, 1, 40, -1, false, "binary");
for (const count of [41, 42]) add(`v1-numeric-${count}`, "7".repeat(count), "L", 1, 1, -1, false);
for (const count of [25, 26]) add(`v1-alphanumeric-${count}`, "A".repeat(count), "L", 1, 1, -1, false);
for (const count of [17, 18]) add(`v1-byte-${count}`, "x".repeat(count), "L", 1, 1, -1, false);
for (const count of [7089, 7090]) add(`v40-numeric-${count}`, "7".repeat(count), "L", 1, 40, -1, false);
for (const count of [2953, 2954]) add(`v40-byte-${count}`, "x".repeat(count), "L", 1, 40, -1, false);
for (const count of [1273, 1274]) add(`v40-high-byte-${count}`, "x".repeat(count), "H", 1, 40, -1, false);
add("invalid-min", "A", "M", 0, 40);
add("invalid-max", "A", "M", 1, 41);
add("invalid-order", "A", "M", 5, 4);
add("invalid-mask-positive", "A", "M", 1, 40, 8);
add("invalid-mask-negative", "A", "M", 1, 40, -2);
assert.equal(new Set(cases.map(value => value.id)).size, cases.length);

function encode(lib, input) {
  const bytes = Buffer.from(input.hex, "hex");
  const segments = input.kind === "text" ? lib.QrSegment.makeSegments(bytes.toString("utf8")) : [lib.QrSegment.makeBytes([...bytes])];
  try {
    const qr = lib.QrCode.encodeSegments(segments, lib.QrCode.Ecc[levels[input.ecl]], input.min, input.max, input.mask, input.boost);
    assert.equal(qr.size, 17 + 4 * qr.version);
    assert(qr.version >= input.min && qr.version <= input.max && qr.mask >= 0 && qr.mask <= 7);
    const bits = Array.from({ length: qr.size * qr.size }, (_, index) => qr.getModule(index % qr.size, Math.floor(index / qr.size)) ? "1" : "0").join("");
    const ecl = Object.keys(levels).find(name => qr.errorCorrectionLevel === lib.QrCode.Ecc[levels[name]]);
    assert(ecl);
    assert.equal(qr.getModule(-1, 0), false);
    assert.equal(qr.getModule(qr.size, qr.size), false);
    return { result: "ok", version: qr.version, size: qr.size, ecl, mask: qr.mask, dark: [...bits].filter(bit => bit === "1").length, sha256: digest(bits), bits };
  } catch (error) {
    if (error.name === "AssertionError") throw error;
    assert.equal(error.name, "RangeError");
    const invalid = input.min < 1 || input.max > 40 || input.max < input.min || input.mask < -1 || input.mask > 7;
    assert.match(error.message, invalid ? /Invalid|range/i : /long/i);
    return { result: invalid ? "invalid-options" : "too-long", version: "", size: "", ecl: "", mask: "", dark: "", sha256: "", bits: "" };
  }
}
const results = [];
for (const input of cases) {
  const reference = encode(official, input);
  assert.deepEqual(encode(naive, input), reference, `${input.id}: Naive UI frozen matrix`);
  assert.deepEqual(encode(site, input), reference, `${input.id}: official site asset matrix`);
  results.push({ input, reference });
}
assert(results.some(value => value.reference.version === 40));
assert.equal(new Set(results.filter(value => value.input.id.startsWith("version-")).map(value => value.reference.version)).size, 40);
assert.equal(new Set(results.filter(value => value.input.id.startsWith("mask-")).map(value => value.reference.mask)).size, 8);
assert.equal(results.filter(value => value.reference.result === "invalid-options").length, 5);
assert.equal(results.filter(value => value.reference.result === "too-long").length, 6);

const inputLines = ["id\tkind\thex\tecl\tmin_version\tmax_version\tmask\tboost"];
const outputLines = ["id\tresult\tversion\tsize\tecl\tmask\tdark\tsha256\trow_major_bits"];
for (const { input, reference } of results) {
  inputLines.push([input.id, input.kind, input.hex, input.ecl, input.min, input.max, input.mask, input.boost ? 1 : 0].join("\t"));
  outputLines.push([input.id, ...Object.values(reference)].join("\t"));
}
// Exact RGBA bytes from reference modules, with a complete quiet zone and no
// antialiasing. These are future Apex bitmap/scene expectations, not an Apex pass.
const pixelLines = ["id\tmodule_px\tquiet_modules\tdark_rgb\tlight_rgb\twidth\tsha256\trgba_hex"];
for (const [id, modulePx, quiet, dark, light] of [["url-M", 4, 4, [0, 0, 0], [255, 255, 255]], ["unicode-H", 3, 4, [0, 0, 0], [255, 255, 255]], ["empty-L", 1, 8, [0, 0, 0], [255, 255, 255]], ["alphanumeric-Q", 2, 4, [20, 40, 70], [240, 250, 255]]]) {
  const qr = results.find(value => value.input.id === id).reference;
  assert.equal(qr.result, "ok");
  const width = (qr.size + 2 * quiet) * modulePx;
  const rgba = Buffer.alloc(width * width * 4);
  for (let y = 0; y < width; y++) for (let x = 0; x < width; x++) {
    const mx = Math.floor(x / modulePx) - quiet;
    const my = Math.floor(y / modulePx) - quiet;
    const ink = mx >= 0 && my >= 0 && mx < qr.size && my < qr.size && qr.bits[my * qr.size + mx] === "1";
    const color = ink ? dark : light;
    rgba.set([...color, 255], (y * width + x) * 4);
  }
  pixelLines.push([id, modulePx, quiet, dark.join(","), light.join(","), width, digest(rgba), rgba.toString("hex")].join("\t"));
}
const write = process.argv.includes("--write");
for (const [name, lines] of [["input.tsv", inputLines], ["matrices.tsv", outputLines], ["pixels.tsv", pixelLines]]) {
  const bytes = Buffer.from(lines.join("\n") + "\n");
  if (write) writeFileSync(resolve(here, name), bytes);
  else assert.deepEqual(readFileSync(resolve(here, name)), bytes, `${name}: stale fixture`);
}
console.log(`Verified ${cases.length} complete matrices/errors across stable-tag Nayuki, Naive UI 2.45.3 and official site asset; 4 reference RGBA fixtures. Apex Rust/Windows/GPU not run.`);
