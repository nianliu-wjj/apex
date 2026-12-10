async page => {
  await page.setViewportSize({width:148,height:86});
  const results = {};
  for (const [name, actions] of Object.entries({
    enter: [['down','Enter'], ['down','Enter'], ['up','Enter']],
    space: [['down','Space'], ['down','Space'], ['up','Space']],
    space_blur: [['down','Space'], ['blur'], ['up','Space']],
    space_tab: [['down','Space'], ['press','Tab'], ['up','Space']],
    shift_space: [['down','Shift'], ['down','Space'], ['up','Shift'], ['up','Space']],
    ctrl_space: [['down','Control'], ['down','Space'], ['up','Space'], ['up','Control']],
    alt_space: [['down','Alt'], ['down','Space'], ['up','Space'], ['up','Alt']],
  })) {
    await page.reload();
    const button = page.getByRole('button', {name:'Submit'});
    await button.focus();
    await button.evaluate(el => {
      window.events = [];
      for (const type of ['keydown','keyup','click','blur']) el.addEventListener(type, e => {
        window.events.push([e.type,e.key ?? null,e.repeat ?? false,e.detail ?? null]);
      });
    });
    results[name] = [];
    for (const [action,key] of actions) {
      if (action === 'blur') await button.blur();
      else await page.keyboard[action](key);
      results[name].push(await button.evaluate(el => ({focus: el.matches(':focus'), active: el.matches(':active'), events: window.events.splice(0)})));
    }
  }
  return {ua:await page.evaluate(() => navigator.userAgent), results};
}
