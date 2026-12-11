async (page) => {
 const c = await page.context().newCDPSession(page);
 await c.send('DOM.enable'); await c.send('CSS.enable');
 const d = await c.send('DOM.getDocument');
 const n = await c.send('DOM.querySelector', {nodeId:d.root.nodeId,selector:'#font-proof'});
 const fonts = await c.send('CSS.getPlatformFontsForNode', {nodeId:n.nodeId});
 const version = await c.send('Browser.getVersion');
 await c.detach(); return {fonts,version};
}
