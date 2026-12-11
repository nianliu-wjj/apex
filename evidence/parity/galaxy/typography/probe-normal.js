async page => {
  if (!/^http:\/\/127\.0\.0\.1:\d+\/reference\.html$/.test(page.url())) throw Error('open the local fixture');
  const result = await page.evaluate(async () => {
    const button = document.querySelector('button');
    if (button.textContent !== 'ill' || !(await document.fonts.load('16px Fixture', 'ill')).length)
      throw Error('Cantarell fixture or text missing');
    return [14, 15, 16, 17, 18, 20].map(size => {
      button.style.fontSize = `${size}px`;
      const rect = button.getBoundingClientRect();
      const marker = document.createElement('span');
      marker.style.cssText = 'display:inline-block;width:0;height:0';
      button.append(marker);
      const after = button.getBoundingClientRect();
      if (after.width !== rect.width || after.height !== rect.height) throw Error('marker changed box');
      const baseline = marker.getBoundingClientRect().y - rect.y;
      marker.remove();
      return [size, rect.width, rect.height, baseline];
    });
  });
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('DOM.enable');
  await cdp.send('CSS.enable');
  const { root } = await cdp.send('DOM.getDocument');
  const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: 'button' });
  const { fonts } = await cdp.send('CSS.getPlatformFontsForNode', { nodeId });
  if (fonts.length !== 1 || !fonts[0].isCustomFont || fonts[0].glyphCount !== 3 || !fonts[0].familyName.includes('Cantarell'))
    throw Error(`wrong glyph source: ${JSON.stringify(fonts)}`);
  const chrome = (await cdp.send('Browser.getVersion')).product;
  await cdp.detach();
  return { chrome, dpr: await page.evaluate(() => devicePixelRatio), text: 'ill', fonts,
    columns: ['fontSize', 'width', 'height', 'baseline'], result };
}
