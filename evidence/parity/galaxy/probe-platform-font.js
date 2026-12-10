async page => {
  if (!/^http:\/\/127\.0\.0\.1:\d+\/(?:[^/]+\/)?reference\.html$/.test(page.url())) throw Error('open the local fixture');
  const cdp = await page.context().newCDPSession(page);
  try {
    await cdp.send('DOM.enable');
    await cdp.send('CSS.enable');
    const {root} = await cdp.send('DOM.getDocument');
    const {nodeId} = await cdp.send('DOM.querySelector', {nodeId: root.nodeId, selector: 'button'});
    return await cdp.send('CSS.getPlatformFontsForNode', {nodeId});
  } finally {
    await cdp.detach();
  }
}
