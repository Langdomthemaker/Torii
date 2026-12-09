// Prism's preload API (window.prism) on Tauri: every channel goes through one Rust command, `call`.
(() => {
  const T = window.__TAURI__;
  const CH = ['init', 'library', 'monitors', 'browse', 'apply', 'stop', 'restore', 'settings', 'favorite', 'download', 'cancel',
    'remove', 'importFiles', 'openExternal', 'openSteam', 'showFolder', 'properties', 'setProperties', 'log', 'win', 'retheme'];
  const api = {};
  // Decorii's own colour is its accent (kit rule); the wallpaper accent it makes colours the desktop, not apps
  for (const c of CH) api[c] = (...args) => T.core.invoke('call', { ch: c, args });
  api.on = (ch, fn) => T.event.listen(ch, e => fn(e.payload));
  window.prism = api;
  // Discover + Workshop rows show the sites' own icons instead of drawn ones
  addEventListener('load', () => T.core.invoke('call', { ch: 'favicons', args: [] }).then(icons => {
    for (const [src, url] of Object.entries(icons || {})) {
      const sel = src === 'workshop' ? '.nav[data-source="workshop"] .ic, .nav[data-filter="workshop"] .ic' : `.nav[data-source="${src}"] .ic`;
      document.querySelectorAll(sel).forEach(el => { const i = new Image(); i.className = 'fav'; i.alt = ''; i.onload = () => el.replaceWith(i); i.src = url; });
    }
  }).catch(() => {}));
  // Electron's -webkit-app-region: drag, the Tauri way
  document.addEventListener('mousedown', e => {
    if (e.button === 0 && e.target.closest('[data-drag]') && !e.target.closest('button, input, [data-nodrag]')) {
      if (e.detail === 2) api.win('max'); else T.window.getCurrentWindow().startDragging();
    }
  });
  // fade the edge of anything that scrolls, only on the side that has more to show (data-fade; see style.css)
  const FADE = '.view, nav, .chips, #chips, .panel .body, .desc';
  const fade = el => {
    const f = [];
    if (el.scrollHeight > el.clientHeight + 1) { if (el.scrollTop > 2) f.push('t'); if (el.scrollTop + el.clientHeight < el.scrollHeight - 2) f.push('b'); }
    if (el.scrollWidth > el.clientWidth + 1) { if (el.scrollLeft > 2) f.push('l'); if (el.scrollLeft + el.clientWidth < el.scrollWidth - 2) f.push('r'); }
    el.dataset.fade = f.join(' ');
  };
  let queued = false;
  const fadeAll = () => { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; document.querySelectorAll(FADE).forEach(fade); }); };
  document.addEventListener('scroll', e => { if (e.target instanceof Element && e.target.matches(FADE)) fade(e.target); }, true);
  new MutationObserver(fadeAll).observe(document.documentElement, { childList: true, subtree: true });
  addEventListener('resize', fadeAll);
})();
