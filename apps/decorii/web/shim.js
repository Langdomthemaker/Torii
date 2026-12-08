// Prism's preload API (window.prism) on Tauri: every channel goes through one Rust command, `call`.
(() => {
  const T = window.__TAURI__;
  const CH = ['init', 'library', 'monitors', 'browse', 'apply', 'stop', 'restore', 'settings', 'favorite', 'download', 'cancel',
    'remove', 'importFiles', 'openExternal', 'openSteam', 'showFolder', 'properties', 'setProperties', 'log', 'win'];
  const api = {};
  // Torii look: the page's one accent is the wallpaper's (every state the backend sends carries it)
  const paint = st => {
    const a = st && (st.accent || (st.state && st.state.accent));
    if (a && a.bg) { document.documentElement.style.setProperty('--accent', a.bg); document.documentElement.style.setProperty('--on-accent', a.fg || '#111'); }
    return st;
  };
  for (const c of CH) api[c] = (...args) => T.core.invoke('call', { ch: c, args }).then(paint);
  api.on = (ch, fn) => T.event.listen(ch, e => fn(ch === 'state' ? paint(e.payload) : e.payload));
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
// WebKitGTK's shared-memory renderer only redraws what changed, and on a see-through window the rest of the
// buffer can come up blank. One full-window redraw after anything changes fixes it, with no constant animation.
(() => {
  let queued = false;
  const full = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      document.documentElement.classList.toggle('torii-redraw');
      requestAnimationFrame(() => { document.documentElement.classList.toggle('torii-redraw'); queued = false; });
    });
  };
  addEventListener('load', () => { full(); setTimeout(full, 400); });
  new MutationObserver(full).observe(document.documentElement, { childList: true, subtree: true });
  ['pointerover', 'pointerout', 'focusin', 'scroll'].forEach(e => addEventListener(e, full, { passive: true, capture: true }));
})();
