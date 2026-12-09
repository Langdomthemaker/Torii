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
})();
