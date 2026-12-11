async page => {
  const fixture = /^http:\/\/127\.0\.0\.1:\d+\/reference\.html(?:\?size=(\d{1,4})x(\d{1,4}))?$/.exec(page.url());
  if (!fixture) throw Error('open the local fixture');
  await page.setViewportSize({width:Number(fixture[1] ?? 196),height:Number(fixture[2] ?? 86)});
  await page.mouse.move(4,4);
  await page.reload();
  const button = page.getByRole('button');
  const states = {};
  const observe = async name => {
    states[name] = await button.evaluate(el => {
      const s = getComputedStyle(el);
      const rect = el.getBoundingClientRect();
      const r = document.createRange();
      r.selectNodeContents(el);
      const box = b => [b.x,b.y,b.width,b.height];
      return {box:box(rect), labelBox:box(r.getBoundingClientRect()), background:s.backgroundColor,
        gradient:s.backgroundImage, border:s.border, radius:s.borderRadius, padding:s.padding,
        font:s.font, foreground:s.color, cursor:s.cursor, outline:s.outline, outlineOffset:s.outlineOffset,
        shadow:s.boxShadow, transform:s.transform, focus:el.matches(':focus'), focusVisible:el.matches(':focus-visible'), active:el.matches(':active')};
    });
    await page.screenshot({path:`chrome-${name}.png`});
  };
  const point = await button.boundingBox();
  if (!point) throw Error('invisible button');
  const center = [point.x+point.width/2, point.y+point.height/2];
  const aria = await button.ariaSnapshot();
  const watch = () => button.evaluate(el => {
    globalThis.clicks = [];
    el.addEventListener('click', e => globalThis.clicks.push(e.detail));
  });
  await watch();
  await observe('default');
  await page.mouse.move(...center);
  await observe('hover');
  await page.mouse.down();
  await observe('pressed');
  await page.mouse.up();
  await page.mouse.down();
  await page.mouse.move(4,4);
  await page.mouse.up();
  const pointer = await page.evaluate(() => globalThis.clicks);
  await page.reload();
  await watch();
  await page.keyboard.press('Tab');
  await observe('focus');
  await page.keyboard.down('Space');
  await observe('space');
  await page.keyboard.up('Space');
  await page.keyboard.press('Enter');
  return {viewport:page.viewportSize(), dpr:await page.evaluate(() => devicePixelRatio), aria, states, pointer,
    keyboard:await page.evaluate(() => globalThis.clicks)};
}
