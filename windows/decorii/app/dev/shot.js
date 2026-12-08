// Off-screen screenshots: PRISM_HIDDEN=1 PRISM_SHOT=<dir> PRISM_VIEWS=library,browse:workshop,drawer,displays,settings electron .
const fs = require('fs');
const path = require('path');
const wait = ms => new Promise(r => setTimeout(r, ms));
exports.run = (win, dir, views) => {
  win.webContents.once('did-finish-load', async () => {
    win.webContents.setFrameRate(10);
    win.setContentSize(1380, 860);
    await wait(+process.env.PRISM_WAIT || 4000);
    for (const v of views) {
      const [view, arg] = v.split(':');
      const js = view === 'drawer' ? `document.querySelector('.card') && document.querySelector('.card').click()`
        : view === 'select' ? `(()=>{document.querySelector('.sel-toggle').click(); setTimeout(()=>[...document.querySelectorAll('.card')].slice(1,4).forEach(c=>c.click()),300);})()`
        : view === 'hover' ? `(()=>{const c=document.querySelectorAll('.card')[1]; c.dispatchEvent(new MouseEvent('mouseenter')); c.classList.add('hov');})()`
        : `document.getElementById('drawer').hidden=true; go(${JSON.stringify(view)}, ${JSON.stringify(view === 'browse' ? { source: arg } : view === 'library' ? { filter: arg || 'all' } : {})})`;
      await win.webContents.executeJavaScript(js).catch(e => console.error(e));
      await wait(view === 'browse' ? 7000 : 2500);
      const img = await win.webContents.capturePage();
      fs.writeFileSync(path.join(dir, `${v.replace(':', '-')}.png`), img.toPNG());
      console.log('shot', v);
    }
    require('electron').app.quit();
  });
};
