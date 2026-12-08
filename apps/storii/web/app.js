// Storii: the page. Backend channels: home, search, details, install, remove, installed, removeInstalled, launch, updates, updateAll, refresh.
const { call, h, esc, toast, nav, icon } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });
const view = () => document.querySelector('.view');

const art = (a, cls = '') => a.icon ? `<img class="${cls}" src="${esc(a.icon)}" alt="">` : `<span class="mono">${esc((a.name || '?')[0])}</span>`;
const tile = a => {
  const t = h(`<button class="tile"><div class="art">${art(a)}</div><b>${esc(a.name)}</b><small>${esc(a.source)}</small></button>`);
  t.onclick = () => details(a.id);
  return t;
};

let home = null;
async function discover(v) {
  v.append(h('<div class="empty"><div class="spinner"></div></div>'));
  home = home || await call('home');
  v.innerHTML = '';
  const c = home.catalogs;
  document.getElementById('catalogs').textContent = c.debian && c.flathub ? 'Debian and Flathub' : c.debian ? 'Debian only: Flathub not fetched yet' : 'No catalog yet';
  if (!home.featured.length && !home.shelves.some(s => s.apps.length)) {
    const e = h(`<div class="empty"><h3>The app catalog isn't here yet</h3><p>Storii needs to fetch the list of apps once (it asks for your password).</p><button class="btn primary">${icon('refresh')}Fetch the catalog</button></div>`);
    e.querySelector('button').onclick = async () => { toast('Fetching the catalog', 'This takes a minute'); if (await call('refresh')) { home = null; discover(view()); } else toast('Couldn\'t fetch the catalog', 'Check the connection and try again', true); };
    v.append(e);
    return;
  }
  // banners: one at a time, change every 7 s while the window is in view
  let i = 0;
  const box = h('<div></div>'), dots = h('<div class="dots"></div>');
  const show = n => {
    i = (n + home.featured.length) % home.featured.length;
    const a = home.featured[i];
    const b = h(`<div class="banner" role="button" tabindex="0"><div class="body">${a.icon ? `<img src="${esc(a.icon)}" alt="">` : ''}<div><div class="kicker">${esc(a.kicker)}</div><h2>${esc(a.name)}</h2><p>${esc(a.summary)}</p></div></div></div>`);
    if (a.screenshot) b.style.backgroundImage = `url("${a.screenshot.replace(/["\\\n]/g, encodeURIComponent)}")`;
    b.onclick = () => details(a.id);
    b.onkeydown = e => { if (e.key === 'Enter') details(a.id); };
    box.replaceChildren(b);
    dots.querySelectorAll('i').forEach((d, k) => d.classList.toggle('on', k === i));
  };
  home.featured.forEach((_, k) => { const d = h('<i></i>'); d.onclick = () => show(k); dots.append(d); });
  if (home.featured.length) { v.append(box, dots); show(0); }
  const timer = setInterval(() => { if (!box.isConnected) return clearInterval(timer); if (document.hasFocus()) show(i + 1); }, 7000);
  for (const s of home.shelves) {
    if (!s.apps.length) continue;
    v.append(h(`<h2 class="sec">${esc(s.title)}<small>${esc(s.sub)}</small></h2>`));
    const row = h('<div class="shelf"></div>');
    s.apps.forEach(a => row.append(tile(a)));
    v.append(row);
  }
}

let lastQuery = '';
async function search(v, q = lastQuery) {
  lastQuery = q;
  v.append(h(`<div class="head"><div><h1>${q ? `Results for ${esc(q)}` : 'Search'}</h1><p>${q ? '' : 'Type above: names, or what you want to do (draw, stream, chat).'}</p></div></div>`));
  if (!q) return;
  const grid = h('<div class="grid results"><div class="spinner"></div></div>');
  v.append(grid);
  const list = await call('search', q);
  if (lastQuery !== q) return;
  grid.innerHTML = '';
  if (!list.length) { grid.replaceWith(h('<div class="empty"><h3>Nothing found</h3><p>Try a shorter word.</p></div>')); return; }
  list.forEach(a => grid.append(tile(a)));
}

async function details(id) {
  const v = view();
  v.innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  v.scrollTop = 0;
  let a;
  try { a = await call('details', id); } catch (e) { v.innerHTML = ''; toast('Can\'t open that app', String(e), true); return; }
  v.innerHTML = '';
  const back = h(`<button class="btn small back">Back</button>`);
  back.onclick = () => history.back();
  const acts = h('<div class="acts"></div>');
  const paintActs = () => {
    acts.innerHTML = '';
    if (a.installed) {
      const rm = h(`<button class="btn danger">${icon('trash')}Remove</button>`);
      rm.onclick = () => act('remove', rm);
      acts.append(rm);
    } else {
      const get = h(`<button class="btn primary">${icon('down')}Get</button>`);
      get.onclick = () => act('install', get);
      acts.append(get);
    }
    if (a.homepage) { const w = h(`<button class="btn">Website</button>`); w.onclick = () => call('open', a.homepage); acts.append(w); }
  };
  const act = async (what, btn) => {
    btn.disabled = true;
    btn.innerHTML = `<span class="spinner" style="width:16px;height:16px"></span>${what === 'install' ? 'Installing' : 'Removing'}`;
    try {
      a.installed = await call(what, a);
      toast(a.installed ? `${a.name} is installed` : `${a.name} was removed`, a.installed ? 'Find it in the launcher (tap Super)' : '');
    } catch (e) { toast(`${a.name}`, String(e), true); }
    paintActs();
  };
  paintActs();
  v.append(back, h(`<div class="app-head"><div class="art">${art(a)}</div><div><h1>${esc(a.name)}</h1><p>${esc(a.summary)}</p></div></div>`));
  v.querySelector('.app-head > div:last-child').append(acts);
  if (a.screenshot) v.append(h(`<img class="shot" src="${esc(a.screenshot)}" alt="Screenshot of ${esc(a.name)}">`));
  const facts = h('<div class="grid facts"></div>');
  [['From', a.source === 'Debian' ? 'Debian (updates with the system)' : 'Flathub (sandboxed)'], ['Made by', a.developer], ['License', a.license]]
    .filter(([, val]) => val).forEach(([k, val]) => facts.append(h(`<div class="box"><small>${k}</small><b>${esc(val)}</b></div>`)));
  v.append(facts);
  if (a.description) v.append(h(`<p class="desc">${esc(a.description)}</p>`));
}

async function installed(v) {
  v.append(h('<div class="head"><div><h1>Installed</h1><p>Everything you can open from the launcher.</p></div></div>'));
  const box = h('<div class="box list"><div class="spinner"></div></div>');
  v.append(box);
  const paint = list => {
    box.innerHTML = '';
    for (const a of list) {
      const r = h(`<div class="row">${a.icon ? `<img src="${esc(a.icon)}" alt="">` : `<span class="ph"></span>`}<div class="l"><b>${esc(a.name)}</b><small>${esc(a.source)}${a.summary ? ' · ' + esc(a.summary) : ''}</small></div></div>`);
      const open = h('<button class="btn small">Open</button>');
      open.onclick = () => call('launch', a).catch(e => toast('Can\'t open it', String(e), true));
      const rm = h('<button class="btn small danger">Remove</button>');
      rm.onclick = async () => {
        if (rm.dataset.sure !== '1') { rm.dataset.sure = '1'; rm.textContent = 'Sure?'; setTimeout(() => { rm.dataset.sure = ''; rm.textContent = 'Remove'; }, 3000); return; }
        rm.disabled = true; rm.textContent = 'Removing';
        try { paint(await call('removeInstalled', a)); toast(`${a.name} was removed`); } catch (e) { toast(a.name, String(e), true); rm.disabled = false; rm.textContent = 'Remove'; }
      };
      r.append(open, rm);
      box.append(r);
    }
  };
  paint(await call('installed'));
}

async function updates(v) {
  v.append(h('<div class="head"><div><h1>Updates</h1><p>Torii saves a snapshot before updating, so an update can always be undone from the boot menu.</p></div></div>'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const paint = u => {
    const all = [...u.debian, ...u.flathub];
    document.getElementById('upd-count').textContent = all.length || '';
    box.innerHTML = '';
    const top = h(`<div class="row"><div class="l"><b>${all.length ? `${all.length} update${all.length === 1 ? '' : 's'} ready` : 'Everything is up to date'}</b><small>${u.debian.length} from Debian · ${u.flathub.length} from Flathub</small></div></div>`);
    const check = h(`<button class="btn small">${icon('refresh')}Check now</button>`);
    check.onclick = async () => { check.disabled = true; await call('refresh'); paint(await call('updates')); };
    top.append(check);
    if (all.length) {
      const go = h(`<button class="btn primary">${icon('down')}Update everything</button>`);
      go.onclick = async () => {
        go.disabled = true; go.textContent = 'Updating';
        try { const r = await call('updateAll'); paint(r.left); toast(r.debian && r.flathub ? 'All updated' : 'Some updates didn\'t finish', r.debian && r.flathub ? '' : 'Try again, or open Mendii', !(r.debian && r.flathub)); } catch (e) { toast('Update failed', String(e), true); }
      };
      top.append(go);
    }
    box.append(top);
    all.slice(0, 200).forEach(x => box.append(h(`<div class="row"><div class="l"><b>${esc(x.name)}</b><small>${esc(x.source)}${x.version ? ' · ' + esc(x.version) : ''}</small></div></div>`)));
  };
  paint(await call('updates'));
}

const go = nav({ discover, search: v => search(v), installed, updates });
// Back button + mouse back: Storii keeps a tiny history of pages
addEventListener('popstate', e => { if (e.state?.page !== 'details') go(e.state?.page || 'discover'); });
document.querySelectorAll('.nav[data-page]').forEach(b => b.addEventListener('click', () => history.pushState({ page: b.dataset.page }, '')));
const _details = details;
details = id => { history.pushState({ page: 'details', id }, ''); return _details(id); }; // eslint-disable-line no-func-assign
addEventListener('popstate', e => { if (e.state?.page === 'details') _details(e.state.id); });

const q = document.getElementById('q');
let qt;
const find = () => { lastQuery = q.value.trim(); go('search'); };
q.addEventListener('input', () => { clearTimeout(qt); qt = setTimeout(find, 300); });
q.addEventListener('keydown', e => { if (e.key === 'Enter') { clearTimeout(qt); find(); } });
document.addEventListener('keydown', e => { if (e.key === '/' && document.activeElement !== q) { e.preventDefault(); q.focus(); } });
call('updates').then(u => { const n = u.debian.length + u.flathub.length; document.getElementById('upd-count').textContent = n || ''; }).catch(() => {});
