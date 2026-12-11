// Execute the frozen component's real watchEffect against a bounded Canvas call recorder.
// This checks operations/defaults, not browser pixels, fonts, CSS layout or GPU performance.
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = path.dirname(fileURLToPath(import.meta.url));
const raw = fs.readFileSync(path.join(root, "reference/Watermark.mjs"), "utf8");
const sha = crypto.createHash("sha256").update(raw).digest("hex");
assert.equal(sha, "40994864091352a3d77c45542fca901ab49ce7c1b4da946c1ecda545004d5ed8");
const code = raw.replace(/^import .*;\r?\n/gm, "").replace(/^export \{.*\};\r?\n?/gm, "");
const results = [];
const tests = [
  { name: "default", ratio: 1, props: { content: "A" } },
  { name: "empty", ratio: 1, props: {} },
  { name: "rotate-gap-offset-lines-dpi2", ratio: 2, props: {
    content: "A\n\nB", rotate: -22, width: 48, height: 64,
    xGap: 8, yGap: 4, xOffset: 4, yOffset: 6, fontColor: "rgba(128,128,128,.12)"
  } },
  { name: "font-size-keeps-default-line-height", ratio: 1, props: {
    content: "A\nB", fontSize: 28
  } },
  ...[1.25, 1.5, 1.75, 2].map(ratio => ({
    name: "fractional-dpi-" + ratio, ratio, props: {
      content: "A", rotate: -22, width: 32.1, height: 33.2,
      xGap: 2.2, yGap: 3.4, xOffset: 3, yOffset: 8,
    }
  })),
];
for (const test of tests) {
  const calls = [];
  const ctx = new Proxy({
    translate: (...args) => calls.push(["translate", ...args]),
    rotate: (...args) => calls.push(["rotate", ...args]),
    strokeRect: (...args) => calls.push(["strokeRect", ...args]),
    clearRect: (...args) => calls.push(["clearRect", ...args]),
    fillText: (...args) => calls.push(["fillText", ...args]),
    measureText: line => ({ width: line.length * 7 }),
  }, { set: (target, key, value) => { target[key] = value; calls.push(["set", key, value]); return true; } });
  const canvas = {
    getContext: () => ctx,
    toDataURL: () => "data:image/png;mock",
  };
  // Model Canvas unsigned-long assignment for these positive bounded inputs.
  // The native browser implementation and pixels remain outside this probe.
  for (const axis of ["width", "height"]) {
    let value = 0;
    Object.defineProperty(canvas, axis, {
      get: () => value,
      set: input => { calls.push(["canvas-assignment", axis, input]); value = Math.trunc(input); },
    });
  }
  const useTheme = () => ({ value: { self: { fontFamily: "sans-serif" } } });
  useTheme.props = {};
  const context = vm.createContext({
    isBrowser: true, warnOnce: (...args) => { throw new Error(JSON.stringify(args)); },
    useConfig: () => ({ mergedClsPrefixRef: { value: "n" } }),
    useTheme, watermarkLight: {}, index_cssr_default: {},
    defineComponent: value => value, ref: value => ({ value }),
    onFontsReady: callback => callback(), watchEffect: callback => callback(),
    openBlock: () => {}, normalizeClass$1: value => value, normalizeStyle: value => value,
    normalizeVNode: value => typeof value === "function" ? value() : value,
    createElementBlock: (tag, props, children) => ({ tag, props, children }),
    document: { createElement: type => { assert.equal(type, "canvas"); return canvas; } },
    window: { devicePixelRatio: test.ratio },
  }, { codeGeneration: { strings: false, wasm: false } });
  const component = new vm.Script(
    "(function() {\n" + code + "\nreturn { props: watermarkProps, component: Watermark_default }; })()"
  ).runInContext(context, { timeout: 2000 });
  const props = {};
  for (const [key, rule] of Object.entries(component.props)) {
    if (rule === Boolean) props[key] = false;
    else if (rule && typeof rule === "object" && "default" in rule) props[key] = rule.default;
  }
  Object.assign(props, test.props);
  const render = component.component.setup(props, { slots: {} })();
  const watermark = render.children[1];
  assert.equal(watermark.props.style.backgroundSize, `${props.xGap + props.width}px`);
  const normalized = JSON.parse(JSON.stringify(calls));
  const op = name => normalized.filter(call => call[0] === name);
  if (test.name === "default") {
    assert.deepEqual([canvas.width, canvas.height], [32, 32]);
    assert.deepEqual(op("rotate"), [["rotate", 0]]);
    assert.deepEqual(op("fillText"), [["fillText", "A", 0, 14]]);
    assert.deepEqual(normalized.find(call => call[0] === "set" && call[1] === "fillStyle"),
      ["set", "fillStyle", "rgba(128, 128, 128, .3)"]);
  } else if (test.name === "empty") {
    assert.deepEqual([canvas.width, canvas.height], [32, 32]);
    assert.deepEqual(op("fillText"), []);
    assert.deepEqual(op("clearRect"), [["clearRect", 0, 0, 32, 32]]);
  } else if (test.name === "rotate-gap-offset-lines-dpi2") {
    assert.deepEqual([canvas.width, canvas.height], [112, 136]);
    assert.equal(op("rotate")[0][1], -22 * (Math.PI / 180));
    assert.deepEqual(op("fillText"), [["fillText", "A", 8, 40],
      ["fillText", "", 8, 68], ["fillText", "B", 8, 96]]);
    assert.deepEqual(normalized.find(call => call[0] === "set" && call[1] === "fillStyle"),
      ["set", "fillStyle", "rgba(128,128,128,.12)"]);
  } else if (test.name === "font-size-keeps-default-line-height") {
    assert.deepEqual(op("fillText"), [["fillText", "A", 0, 14], ["fillText", "B", 0, 28]]);
    assert.deepEqual(normalized.find(call => call[0] === "set" && call[1] === "font"),
      ["set", "font", "normal  400  28px/14px sans-serif"]);
  } else {
    assert.deepEqual([canvas.width, canvas.height],
      [Math.trunc((32.1 + 2.2) * test.ratio), Math.trunc((33.2 + 3.4) * test.ratio)]);
    assert.equal(op("rotate")[0][1], -22 * (Math.PI / 180));
    assert.deepEqual(op("fillText"), [["fillText", "A", 3 * test.ratio, 22 * test.ratio]]);
  }
  results.push({ name: test.name, ratio: test.ratio, tile: [canvas.width, canvas.height],
    background_size: watermark.props.style.backgroundSize,
    aspect_auto_height: (props.xGap + props.width) * canvas.height / canvas.width,
    props, calls });
}
const output = {
  authority: "frozen-source-call-replay",
  source_package: "naive-ui", source_version: "2.45.3", source_sha256: sha,
  coverage: "Actual frozen watchEffect and render operations with mocked Canvas assignment, font measurement and VNodes",
  limitations: [
    "Canvas and font measurement are mocks; this is not a pixel/browser comparison.",
    "No render/CSS layout, image loading, cross/globalRotate/fullscreen, anti-tamper, native GPU/software or performance measurement."
  ], cases: results,
};
fs.writeFileSync(path.join(root, "reference-contract.json"), JSON.stringify(output, null, 2) + "\n");

