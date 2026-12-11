async page => {
  if (!/^http:\/\/127\.0\.0\.1:\d+\/reference\.html$/.test(page.url())) throw Error('open the local fixture');
  await page.setViewportSize({width:196,height:86});
  await page.mouse.move(4,4);
  await page.reload();
  const button = page.getByRole('button');
  const box = await button.boundingBox();
  const x = box.x + box.width / 2, mid = box.y + box.height / 2;
  const edgeTop = box.y + 2, edgeBottom = box.y + box.height + 2;
  const watch = () => button.evaluate(el => {
    globalThis.events = [];
    for (const type of ['mousedown', 'mouseup', 'click']) document.addEventListener(type,
      e => globalThis.events.push([type,e.target === el, e.detail]));
  });
  const read = () => button.evaluate((el, {x,edgeTop,edgeBottom}) => ({
    top:el.getBoundingClientRect().top, active:el.matches(':active'), hover:el.matches(':hover'),
    topHit:document.elementFromPoint(x,edgeTop) === el, bottomHit:document.elementFromPoint(x,edgeBottom) === el,
    events:globalThis.events
  }),{x,edgeTop,edgeBottom});
  await watch();
  const normal = await read();
  await page.mouse.move(x,mid); await page.mouse.down();
  const pressed = await read();
  await page.mouse.move(4,4);
  const leave = await read();
  await page.mouse.move(x,mid);
  const reenter = await read();
  await page.mouse.move(x,edgeBottom); await page.mouse.up();
  const releaseBottom = await read();
  await page.reload(); await watch();
  await page.mouse.move(x,edgeTop); await page.mouse.down();
  const pressTop = await read();
  await page.mouse.up();
  const releaseTop = await read();
  return {normal, pressed, leave, reenter, releaseBottom, pressTop, releaseTop};
}