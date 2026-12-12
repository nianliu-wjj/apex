/* Harness only: actual rendering belongs to the unmodified frozen Naive UMD component. */
(async () => {
  "use strict";
  const cases = await (await fetch("/cases.json")).json();
  const { createApp, h, nextTick, ref } = Vue;
  const selected = ref(cases[0]);
  const clicks = ref(0);
  const changed = ref(0);
  const errors = [];
  window.addEventListener("error", event => errors.push(String(event.error || event.message)));
  window.addEventListener("unhandledrejection", event => errors.push(String(event.reason)));
  const ready = async () => {
    await document.fonts.ready;
    await nextTick();
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const mark = document.querySelector("#frame .n-watermark");
    if (!mark || !mark.style.backgroundImage.includes("data:image/png;base64,")) {
      throw new Error("Frozen Naive Watermark has not produced its PNG background");
    }
  };
  function props(item) {
    return {
      content: item.text, rotate: item.angle,
      debug: item.debug, cross: item.cross,
      fontColor: `rgba(128,128,128,${item.opacity})`,
      width: item.tile[0], height: item.tile[1],
      xGap: item.gap[0], yGap: item.gap[1], xOffset: item.offset[0], yOffset: item.offset[1],
      fontSize: item.fontSize, lineHeight: item.lineHeight,
      fontWeight: item.fontWeight, fontFamily: item.fontFamily,
      style: { width: "320px", height: "192px" },
    };
  }
  createApp({
    render() {
      return [
        h("div", { id: "frame", "aria-label": "Reference frame" }, [
          h(naive.NWatermark, props(selected.value), {
            default: () => h("button", {
              id: "under", "aria-label": "Activate background",
              onClick: () => { clicks.value += 1; },
              style: { background: clicks.value === 0 ? "rgb(255,255,255)" : "rgb(235,245,255)" },
            }),
          }),
        ]),
        h("nav", { id: "controls", "aria-label": "Watermark cases" }, cases.map(item =>
          h("button", {
            "data-case": item.name, onClick: () => {
              selected.value = item;
              changed.value += 1;
              clicks.value = 0;
            },
          }, item.name))),
        h("div", { id: "font-proof" }, "Arial font probe A CONFIDENTIAL"),
        h("output", { id: "status" }, `${selected.value.name}; changes=${changed.value}; clicks=${clicks.value}`),
      ];
    },
  }).mount("#app");
  window.reference = {
    source: "naive-ui@2.45.3 frozen dist/index.prod.js NWatermark + vue@3.5.34",
    ready,
    async capture() {
      await ready();
      const mark = document.querySelector("#frame .n-watermark");
      const computed = getComputedStyle(mark);
      const backgroundImage = mark.style.backgroundImage;
      const match = backgroundImage.match(/data:image\/png;base64,[A-Za-z0-9+/=]+/);
      if (!match) throw new Error("Actual mounted background is not a PNG data URL");
      const dataURL = match[0];
      const image = new Image();
      image.src = dataURL;
      await image.decode();
      const decoded = document.createElement("canvas");
      decoded.width = image.naturalWidth;
      decoded.height = image.naturalHeight;
      const context = decoded.getContext("2d", { willReadFrequently: true });
      context.drawImage(image, 0, 0);
      const rgba = context.getImageData(0, 0, decoded.width, decoded.height).data;
      const alphaHistogram = new Array(256).fill(0);
      let nonzeroAlpha = 0;
      for (let index = 3; index < rgba.length; index += 4) {
        alphaHistogram[rgba[index]] += 1;
        if (rgba[index] !== 0) nonzeroAlpha += 1;
      }
      let binary = "";
      for (let index = 0; index < rgba.length; index += 32768) {
        binary += String.fromCharCode(...rgba.subarray(index, index + 32768));
      }
      const rect = mark.getBoundingClientRect();
      return {
        authority: "actual frozen Naive mounted component and browser-decoded PNG",
        package: this.source, case: JSON.parse(JSON.stringify(selected.value)),
        props: props(selected.value), changed: changed.value, clicks: clicks.value,
        deviceScale: window.devicePixelRatio,
        browser: { userAgent: navigator.userAgent, platform: navigator.platform },
        font: { familyRequested: "Arial", readyStatus: document.fonts.status,
          check14: document.fonts.check('14px "Arial"'),
          boundaries: "FontFaceSet.check alone does not identify the font file actually used by Canvas" },
        mounted: { inlineStyle: mark.getAttribute("style"),
          bounds: [rect.x, rect.y, rect.width, rect.height],
          backgroundSize: computed.backgroundSize, backgroundImage,
          backgroundPosition: computed.backgroundPosition,
          backgroundRepeat: computed.backgroundRepeat, pointerEvents: computed.pointerEvents,
          transform: computed.transform, zIndex: computed.zIndex,
          containerClass: mark.parentElement.className },
        tile: { width: decoded.width, height: decoded.height, bytes: rgba.length,
          dataURL, rgbaBase64: btoa(binary), nonzeroAlpha, alphaHistogram,
          maxAlpha: alphaHistogram.findLastIndex(count => count !== 0) },
        errors,
      };
    },
  };
  await ready();
  document.documentElement.dataset.referenceReady = "true";
})().catch(error => {
  console.error(error);
  document.body.dataset.referenceFailure = String(error);
});
