async page => {
  if (!/^http:\/\/127\.0\.0\.1:\d+\/reference\.html$/.test(page.url())) throw Error('open the local font fixture');
  await page.setContent(`<!doctype html><style>
    @font-face { font-family: CantarellFixture; src: url(/cantarell.ttf) format('truetype'); }
    body { margin: 0; font: 16px CantarellFixture, sans-serif; }
    button { display: block; box-sizing: border-box; border: 0; width: 68px; padding: 8px;
      font: inherit; text-align: center; }
    section button { font-size: 20px; width: 160px; }
    #relative { line-height: 150%; }
    #unitless { line-height: 1.5; }
  </style><button id="wrapped">fill fill fill</button>
  <section id="relative"><button>fill</button></section>
  <section id="unitless"><button>fill</button></section>`);
  const cdp = await page.context().newCDPSession(page);
  const browser = (await cdp.send('Browser.getVersion')).product;
  await cdp.detach();
  const metrics = await page.evaluate(async () => {
    if (!(await document.fonts.load('16px CantarellFixture')).length) throw Error('fixture font not loaded');
    const relative = document.querySelector('#relative button');
    const unitless = document.querySelector('#unitless button');
    const button = document.querySelector('#wrapped');
    const read = lineHeight => {
      button.style.lineHeight = lineHeight;
      const range = document.createRange();
      range.selectNodeContents(button);
      return {
        computed: getComputedStyle(button).lineHeight,
        width: button.offsetWidth, height: button.offsetHeight,
        lines: Array.from(range.getClientRects(), ({ x, y, width }) => ({ x, y, width }))
      };
    };
    return {
      absolute: read('30px'), proportional: read('1.5'),
      childFromPercent: getComputedStyle(relative).lineHeight,
      childFromUnitless: getComputedStyle(unitless).lineHeight
    };
  });
  for (const [key, height, step] of [['absolute', 76, 30], ['proportional', 64, 24]]) {
    const m = metrics[key];
    if (m.height !== height || m.lines.length !== 2 || m.lines[1].y - m.lines[0].y !== step ||
        m.lines.some(({ x, width }) => Math.abs(2 * x + width - m.width) > 0.05)) {
      throw Error(`unexpected reference geometry: ${JSON.stringify(m)}`);
    }
  }
  if (metrics.childFromPercent !== '24px' || metrics.childFromUnitless !== '30px') throw Error('inheritance changed');
  return { browser, dpr: await page.evaluate(() => devicePixelRatio), ...metrics };
}
