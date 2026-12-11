async initial => {
  const url = initial.url();
  if (!/^http:\/\/127\.0\.0\.1:\d+\/reference\.html\?size=\d{1,4}x\d{1,4}$/.test(url)) throw Error('open the local fixture');
  const cdp = await initial.context().newCDPSession(initial);
  const {product: browser} = await cdp.send('Browser.getVersion');
  await cdp.detach();
  const cases = {};
  for (const [deviceScaleFactor, sizes] of [[1, [[196,86]]], [1.25, [[212,124]]], [1.5, [[212,124], [188,48]]], [2, [[113,91], [87,18]]]]) {
    const context = await initial.context().browser().newContext({deviceScaleFactor});
    try {
      const page = await context.newPage();
      await page.goto(url);
      for (const [width, height] of sizes) {
        await page.setViewportSize({width, height});
        // Let the resized viewport present before using it as an input baseline.
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        const target = page.locator('.container');
        const id = `${width}x${height}-${deviceScaleFactor}`;
        const geometry = await target.evaluate(el => {
          const {x, y, width, height} = el.getBoundingClientRect();
          const {backgroundSize, backgroundImage, backgroundColor, cursor} = getComputedStyle(el);
          return {box: [x, y, width, height], dpr: devicePixelRatio, backgroundSize, backgroundImage,
            backgroundColor, cursor, scroll: [document.scrollingElement.scrollWidth, document.scrollingElement.scrollHeight]};
        });
        const aria = await target.ariaSnapshot();
        if (geometry.box.join() !== `0,0,${width},${height}` || geometry.dpr !== deviceScaleFactor ||
            geometry.cursor !== 'auto' || geometry.scroll.join() !== `${width},${height}` || aria) {
          throw Error(`fixture is not an inert viewport fill: ${JSON.stringify({geometry, aria})}`);
        }
        const baseline = await page.screenshot({path: `chrome-${id}.png`});
        const steps = [];
        const check = async name => {
          const focus = await page.evaluate(() => document.activeElement.tagName);
          if (focus !== 'BODY') throw Error(`unexpected ${id} ${name} focus: ${focus}`);
          const unchanged = baseline.equals(await page.screenshot({path: `chrome-${id}-${name}.png`}));
          steps.push({name, focus, unchanged});
        };
        await page.mouse.move(width / 2, height / 2);
        await check('hover');
        await page.mouse.down();
        await check('pointer-down');
        await page.mouse.up();
        await check('click');
        for (const key of ['Tab', 'Space', 'Enter']) {
          await page.keyboard.press(key);
          await check(key);
        }
        cases[id] = {...geometry, aria, steps};
      }
    } finally {
      await context.close();
    }
  }
  return {browser, cases};
}
