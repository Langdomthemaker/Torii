// Fake Tauri for the look loop: torii.call(ch) answers from FIX (fixtures/<app>.js). Nothing on this PC changes.
(() => {
  const FIX = window.FIX || {};
  const listeners = {};
  const slow = +new URLSearchParams(location.hash.slice(1)).get('slow') || 0; // #slow=5000: see the loading states
  const invoke = async (_cmd, { ch, args }) => {
    if (slow && !['accent', 'win', 'open'].includes(ch)) await new Promise(r => setTimeout(r, slow));
    const f = FIX[ch];
    if (f === undefined) { console.warn('look: no fixture for', ch); return null; }
    const v = typeof f === 'function' ? f(...(args || [])) : f;
    return v === undefined ? null : JSON.parse(JSON.stringify(v));
  };
  window.__TAURI__ = {
    core: { invoke },
    event: { listen: async (ch, fn) => { (listeners[ch] = listeners[ch] || []).push(fn); return () => {}; } },
    window: { getCurrentWindow: () => ({ startDragging() {} }) },
  };
  document.hasFocus = () => true; // headless has no focus; the real window does (Decorii pauses when unfocused)
  // headless doesn't run CSS transitions to the end, so the page you left stays half-lit: no nav transitions in shots
  addEventListener('DOMContentLoaded', () => document.head.append(Object.assign(document.createElement('style'), { textContent: '.nav,.nav .ic{transition:none!important}' })));
  window.lookEmit = (ch, payload) => (listeners[ch] || []).forEach(fn => fn({ payload }));
  // #page=tweak  opens a sidebar page;  #js=code  runs after load (e.g. details('gimp'))
  addEventListener('load', () => setTimeout(() => {
    const p = new URLSearchParams(location.hash.slice(1));
    if (p.get('page')) document.querySelector(`.nav[data-page="${p.get('page')}"], .nav[data-view="${p.get('page')}"]`)?.click();
    if (p.get('js')) setTimeout(() => (0, eval)(p.get('js')), 200);
  }, 150));
})();
