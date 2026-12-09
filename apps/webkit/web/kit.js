// Torii apps: the shared page side. window.torii = { call, on, h, esc, toast, nav, icon, fmt }.
(() => {
  const T = window.__TAURI__;

  // anything slower than a blink shows the loading bar (body.busy) until every call is back
  let pending = 0, busyT;
  const busy = d => { pending += d; clearTimeout(busyT); if (pending > 0) busyT = setTimeout(() => document.body.classList.add('busy'), 150); else document.body.classList.remove('busy'); };
  const call = (ch, ...args) => {
    if (ch === 'win' || ch === 'open' || ch === 'accent') return T.core.invoke('call', { ch, args });
    busy(1);
    return T.core.invoke('call', { ch, args }).catch(e => { failed(); throw e; }).finally(() => busy(-1));
  };
  // A call failed and nothing else is loading: a page-level spinner that is still turning will never finish, so say so and offer a retry
  // (after a moment, so a page's own error handling goes first)
  let failTimer, reload = () => {};
  const failed = () => {
    clearTimeout(failTimer);
    failTimer = setTimeout(() => {
      if (pending > 0) return;
      document.querySelectorAll('.view .spinner').forEach(s => {
        if (s.closest('button, .toast')) return;
        const b = h('<div class="empty"><h3>That didn\'t load</h3><p>Check the connection, then try again.</p><button class="btn">Try again</button></div>');
        b.querySelector('button').onclick = () => reload();
        (s.closest('.empty') || s.parentElement).replaceWith(b);
      });
    }, 400);
  };
  const on = (ch, fn) => T.event.listen(ch, e => fn(e.payload));

  const h = html => { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstElementChild; };
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function toast(title, sub = '', err = false) {
    let box = document.getElementById('toasts');
    if (!box) { box = h('<div id="toasts"></div>'); document.body.append(box); }
    const t = h(`<div class="toast${err ? ' err' : ''}" role="status"><b>${esc(title)}</b>${sub ? `<small>${esc(sub)}</small>` : ''}</div>`);
    t.onclick = () => t.remove();
    box.append(t);
    setTimeout(() => t.remove(), err ? 8000 : 4000);
  }

  // Sidebar navigation: buttons with data-page; pages are render functions given the .view element.
  function nav(pages, first) {
    const view = document.querySelector('.view');
    const go = id => {
      document.querySelectorAll('.nav[data-page]').forEach(b => b.classList.toggle('on', b.dataset.page === id));
      // each visit gets its own container: a slow page that finishes after you left writes into one nobody sees
      const box = document.createElement('div');
      box.style.display = 'contents';
      view.replaceChildren(box);
      view.scrollTop = 0;
      reload = () => go(id);
      Promise.resolve(pages[id](box)).catch(e => toast('Something went wrong', String(e), true));
    };
    document.querySelectorAll('.nav[data-page]').forEach(b => b.addEventListener('click', () => go(b.dataset.page)));
    go(first || Object.keys(pages)[0]);
    return go;
  }

  // Small line icons, drawn by hand for Torii (24px grid, 2px stroke).
  const P = {
    home: 'M4 11l8-7 8 7v9a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z',
    search: 'M11 4a7 7 0 1 1 0 14 7 7 0 0 1 0-14zM16 16l4 4',
    grid: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
    down: 'M12 4v11M7 10l5 5 5-5M5 20h14',
    up: 'M12 20V9M7 14l5-5 5 5M5 4h14',
    check: 'M5 12l5 5 9-10',
    gear: 'M12 9a3 3 0 1 1 0 6 3 3 0 0 1 0-6zM12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4',
    pulse: 'M3 12h4l2-5 4 10 2-5h6',
    clock: 'M12 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16zM12 8v4l3 2',
    wrench: 'M14 6a4 4 0 0 0 5 5l-8 8a2 2 0 0 1-3-3l8-8a4 4 0 0 1-2-2z',
    pad: 'M7 8h10a4 4 0 0 1 4 5l-1 4a2 2 0 0 1-3.5.8L15 16H9l-1.5 1.8A2 2 0 0 1 4 17l-1-4a4 4 0 0 1 4-5zM8 11v3M6.5 12.5h3M16 11.5h.01M18 13.5h.01',
    bolt: 'M13 3L5 14h6l-1 7 8-11h-6z',
    cpu: 'M7 7h10v10H7zM10 10h4v4h-4zM9 3v4M15 3v4M9 17v4M15 17v4M3 9h4M3 15h4M17 9h4M17 15h4',
    screen: 'M3 5h18v11H3zM8 20h8M12 16v4',
    sound: 'M4 9h4l5-4v14l-5-4H4zM17 9a4 4 0 0 1 0 6',
    bt: 'M7 7l10 10-5 4V3l5 4L7 17',
    keyboard: 'M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M7 14h10',
    mouse: 'M12 3a5 5 0 0 1 5 5v8a5 5 0 0 1-10 0V8a5 5 0 0 1 5-5zM12 7v3',
    power: 'M12 3v8M7 6a7 7 0 1 0 10 0',
    brush: 'M14 4l6 6-8 8H6v-6zM4 20h4',
    window: 'M3 5h18v14H3zM3 9h18',
    star: 'M12 4l2.5 5 5.5.8-4 3.9.9 5.5-4.9-2.6-4.9 2.6.9-5.5-4-3.9 5.5-.8z',
    term: 'M5 8l4 4-4 4M12 16h7',
    book: 'M5 4h10a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3zM5 17a3 3 0 0 1 3-3h10',
    box: 'M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8',
    info: 'M12 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16zM12 11v5M12 8h.01',
    x: 'M6 6l12 12M18 6L6 18',
    refresh: 'M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5',
    trash: 'M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13',
    folder: 'M3 6h6l2 2h10v11H3z',
    lock: 'M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3',
    moon: 'M20 14A8 8 0 1 1 10 4a6 6 0 0 0 10 10z',
    list: 'M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01',
    wifi: 'M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01',
    eye: 'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 9a3 3 0 1 1 0 6 3 3 0 0 1 0-6z',
    copy: 'M8 8h11v12H8zM5 16V4h11',
    play: 'M7 4l13 8-13 8z',
  };
  const icon = (name, cls = 'ic') => `<svg class="${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${P[name] || P.info}"/></svg>`;

  const fmt = {
    bytes: b => { b = +b || 0; const u = ['B', 'KB', 'MB', 'GB', 'TB']; let i = 0; while (b >= 1024 && i < u.length - 1) { b /= 1024; i++; } return `${b < 10 && i ? b.toFixed(1) : Math.round(b)} ${u[i]}`; },
    pct: v => `${Math.round(v)}%`,
  };

  window.torii = { call, on, h, esc, toast, nav, icon, fmt };



  // fade the edge of anything that scrolls, only on the side that has more to show (data-fade="t b l r"; see kit.css)
  const FADE = '.view, nav, pre.out, .shelf, .chips, .modal, .term .log, .picker, .applist';
  const fade = el => {
    const f = [];
    if (el.scrollHeight > el.clientHeight + 1) { if (el.scrollTop > 2) f.push('t'); if (el.scrollTop + el.clientHeight < el.scrollHeight - 2) f.push('b'); }
    if (el.scrollWidth > el.clientWidth + 1) { if (el.scrollLeft > 2) f.push('l'); if (el.scrollLeft + el.clientWidth < el.scrollWidth - 2) f.push('r'); }
    el.dataset.fade = f.join(' ');
  };
  let fadeQueued = false;
  const fadeAll = () => { if (fadeQueued) return; fadeQueued = true; requestAnimationFrame(() => { fadeQueued = false; document.querySelectorAll(FADE).forEach(fade); }); };
  document.addEventListener('scroll', e => { if (e.target instanceof Element && e.target.matches(FADE)) fade(e.target); }, true);
  new MutationObserver(fadeAll).observe(document.documentElement, { childList: true, subtree: true });
  addEventListener('resize', fadeAll);

  // a Torii app is one page: no form submit or link may navigate it away (that leaves an empty, see-through window)
  document.addEventListener('submit', e => e.preventDefault(), true);
  document.addEventListener('click', e => { const a = e.target.closest('a[href]'); if (a) { e.preventDefault(); if (/^https:\/\//.test(a.href)) call('open', a.href); } }, true);

  // window: drag the sidebar/top bar, double-click to maximize, the three dots
  document.addEventListener('mousedown', e => {
    if (e.button !== 0 || !e.target.closest('[data-drag]') || e.target.closest('button, input, select, a, [data-nodrag]')) return;
    if (e.detail === 2) call('win', 'max').catch(() => {}); else T.window.getCurrentWindow().startDragging();
  });
  document.addEventListener('click', e => { const b = e.target.closest('[data-win]'); if (b) call('win', b.dataset.win).catch(() => {}); });
  document.addEventListener('keydown', e => { if (e.ctrlKey && (e.key === 'q' || e.key === 'w')) call('win', 'close').catch(() => {}); });
})();
