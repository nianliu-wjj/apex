async page => {
 const weights = [1,99.5,100,349.5,350,549.5,550,749.5,750,899.5,900,950,1000];
 return await page.evaluate(weights => {
   const parent = document.createElement('div'), span = document.createElement('span');
   document.body.append(parent); parent.append(span);
   const rows = weights.map(w => {
     parent.style.fontWeight = w;
     return [w, ...['bolder','lighter','inherit','initial'].map(x => {
       span.style.fontWeight = x;
       return Number(getComputedStyle(span).fontWeight);
     })];
   });
   return {browser: navigator.userAgent, columns:['parent','bolder','lighter','inherit','initial'], rows};
 }, weights);
}
