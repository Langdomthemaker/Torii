// Storii: the page. Backend channels: home, search, details, install, remove, installed, removeInstalled, launch, updates, updateAll, refresh.
const { call, h, esc, toast, nav, icon, fmt } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });
const view = () => document.querySelector('.view');

const art = (a, cls = '') => a.icon ? `<img class="${cls}" src="${esc(a.icon)}" alt="">` : `<span class="mono">${esc((a.name || '?')[0])}</span>`;
const tile = a => {
  const t = h(`<button class="tile"><div class="art">${art(a)}</div><b>${esc(a.name)}</b><small>${esc(a.source)}</small></button>`);
  t.onclick = () => details(a.id);
  return t;
};

// The app lists (Debian's and Flathub's) are fetched once per install with one password. Ask for it right away instead of leaving
// pages that look empty; if it's cancelled or fails there's a button to try again.
function catalogGate(box, again) {
  const ask = () => {
    box.replaceChildren(h('<div class="empty"><div class="spinner"></div><h3>Getting the app catalog</h3><p>Storii downloads the list of apps once. It asks for your password, then takes about a minute.</p></div>'));
    call('refresh').then(ok => ok ? (home = null, again()) : retry()).catch(retry);
  };
  const retry = () => {
    const e = h(`<div class="empty"><h3>The app catalog isn't here yet</h3><p>It wasn't fetched: check the connection, or enter the password when asked.</p><button class="btn primary">${icon('refresh')}Fetch the catalog</button></div>`);
    e.querySelector('button').onclick = ask;
    box.replaceChildren(e);
  };
  ask();
}
const catalogMissing = async () => { const c = await call('catalogs'); return !c.debian || !c.flathub; };

let home = null;
async function discover(v) {
  v.append(h('<div class="empty"><div class="spinner"></div></div>'));
  home = home || await call('home');
  v.innerHTML = '';
  const c = home.catalogs;
  document.getElementById('catalogs').textContent = c.debian && c.flathub ? 'Debian and Flathub' : c.debian ? 'Debian only: Flathub not fetched yet' : 'No catalog yet';
  // banners: one at a time, change every 7 s while the window is in view
  let i = 0;
  const box = h('<div></div>'), dots = h('<div class="dots"></div>');
  const show = n => {
    i = (n + home.featured.length) % home.featured.length;
    const a = home.featured[i];
    const b = h(`<div class="banner" role="button" tabindex="0"><div class="body">${a.icon ? `<img src="${esc(a.icon)}" alt="">` : ''}<div><div class="kicker">${esc(a.kicker)}</div><h2>${esc(a.name)}</h2><p>${esc(a.summary)}</p></div></div></div>`);
    // a bright store-front color first; the screenshot replaces it only once it has really loaded
    b.classList.add(`c${i % 4}`);
    if (a.screenshot) { const im = new Image(); im.onload = () => { b.classList.remove(`c${i % 4}`); b.style.backgroundImage = `url("${im.src}")`; }; im.src = a.screenshot; }
    b.onclick = () => details(a.id);
    b.onkeydown = e => { if (e.key === 'Enter') details(a.id); };
    box.replaceChildren(b);
    dots.querySelectorAll('i').forEach((d, k) => d.classList.toggle('on', k === i));
  };
  home.featured.forEach((_, k) => { const d = h('<i></i>'); d.onclick = () => show(k); dots.append(d); });
  if (home.featured.length) { v.append(box, dots); show(0); }
  const timer = setInterval(() => { if (!box.isConnected) return clearInterval(timer); if (document.hasFocus()) show(i + 1); }, 7000);
  if (!c.debian || !c.flathub) { const gate = h('<div></div>'); v.append(gate); catalogGate(gate, () => { v.innerHTML = ''; discover(v); }); return; }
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
  if (!list.length) {
    const e = h('<div class="empty"><h3>Nothing found</h3><p>Try a shorter word.</p></div>');
    grid.replaceWith(e);
    if (await catalogMissing()) catalogGate(e, () => { v.innerHTML = ''; search(v, q); });   // an empty catalog is why nothing was found
    return;
  }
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
  [['From', a.source === 'Debian' ? 'Debian (updates with the system)' : a.source === 'GitHub' ? 'GitHub releases (checked against its published checksums)' : a.source === 'Torii' ? 'Torii (updates with Torii)' : 'Flathub (sandboxed)'], ['Made by', a.developer], ['License', a.license]]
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
      rm.onclick = () => removeDialog(a, paint);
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
    check.onclick = async () => { check.disabled = true; try { await call('refresh'); paint(await call('updates')); } catch (e) { check.disabled = false; toast('Couldn\'t check', String(e), true); } };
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

// Remove completely: show exactly what goes (packages + folders in your home), then do it
async function removeDialog(a, after) {
  const back = h('<div class="modal-back"><div class="modal box"><div class="empty" style="padding:30px"><div class="spinner"></div></div></div></div>');
  document.body.append(back);
  const m = back.querySelector('.modal');
  const onKey = e => { if (e.key === 'Escape') close(); };
  const close = () => { document.removeEventListener('keydown', onKey); back.remove(); };
  document.addEventListener('keydown', onKey);
  back.onclick = e => { if (e.target === back) close(); };
  let plan, prefs;
  try { [plan, { prefs }] = await Promise.all([call('removePlan', a), call('prefs')]); } catch (e) { close(); toast(`Can't remove ${a.name}`, String(e), true); return; }
  const big = f => f.size > 1e9;
  const sz = f => f.size === 18446744073709552000 || f.size > 1e15 ? 'big' : fmt.bytes(f.size);
  m.innerHTML = `<h2 style="font-size:19px;margin-bottom:4px">Remove ${esc(a.name)}?</h2>
    <p style="color:var(--dim);margin-bottom:12px">${plan.kind === 'flatpak' ? 'The app, plus Flatpak parts nothing else uses any more.' : 'The app and the packages only it needed, so nothing is left behind.'}</p>
    ${plan.blocked ? `<div class="tip bad">${esc(plan.blocked)}</div>` : ''}
    <h3 class="mini">${plan.packages.length} package${plan.packages.length === 1 ? '' : 's'}</h3><div class="pkgs mono">${plan.packages.map(esc).join(' ')}</div>
    ${plan.folders.length ? `<h3 class="mini">Its folders in your home</h3><div class="folders"></div><small style="color:var(--faint)">Big folders start unticked: they may hold things you want, like a game library.</small>` : '<p style="color:var(--faint);margin-top:8px">No folders of its own in your home.</p>'}
    <div class="acts" style="display:flex;gap:8px;justify-content:flex-end;margin-top:16px"></div>`;
  const fl = m.querySelector('.folders');
  plan.folders.forEach(f => {
    const on = prefs.removeData && !big(f);
    const r = h(`<label class="fold"><input type="checkbox" ${on ? 'checked' : ''}><span class="mono">${esc(f.show)}</span><em>${sz(f)}</em></label>`);
    r.querySelector('input').dataset.path = f.path;
    fl.append(r);
  });
  const acts = m.querySelector('.acts');
  const cancel = h('<button class="btn">Keep it</button>'); cancel.onclick = close;
  const go = h(`<button class="btn danger">${icon('trash')}Remove completely</button>`);
  go.disabled = !!plan.blocked;
  go.onclick = async () => {
    go.disabled = true; go.innerHTML = '<span class="spinner" style="width:16px;height:16px"></span>Removing';
    const ticked = [...m.querySelectorAll('.folders input:checked')].map(i => i.dataset.path);
    try { const r = await call('removeCompletely', a, ticked); close(); after(r.list); toast(`${a.name} is gone`, r.folders ? `and ${r.folders} folder${r.folders === 1 ? '' : 's'}` : ''); }
    catch (e) { toast(`${a.name}`, String(e), true); go.disabled = false; go.innerHTML = `${icon('trash')}Remove completely`; }
  };
  acts.append(cancel, go);
}

async function categories(v) {
  v.append(h('<div class="head"><div><h1>Categories</h1><p>Browse by what you want to do.</p></div></div>'));
  const grid = h('<div class="grid cats"></div>');
  v.append(grid);
  (await call('categories')).forEach((c, i) => {
    const b = h(`<button class="cat c${i % 4}"><b>${esc(c.title)}</b><small>${esc(c.sub)}</small><span class="eg">${(c.examples || []).map(x => `<i>${esc(x)}</i>`).join('')}</span></button>`);
    b.onclick = () => openCategory(c);
    grid.append(b);
  });
}

async function openCategory(c) {
  const v = view();
  v.innerHTML = '';
  history.pushState({ page: 'categories' }, '');
  const back = h('<button class="btn small back">Back</button>'); back.onclick = () => history.back();
  v.append(back, h(`<div class="head"><div><h1>${esc(c.title)}</h1><p>${esc(c.sub)}</p></div></div>`));
  const grid = h('<div class="grid results"><div class="spinner"></div></div>');
  v.append(grid);
  const r = await call('category', c.id);
  grid.innerHTML = '';
  if (!r.apps.length) {
    const e = h('<div class="empty"><h3>Nothing here yet</h3><p>Try again in a moment.</p></div>');
    grid.replaceWith(e);
    if (await catalogMissing()) catalogGate(e, () => openCategory(c));
    return;
  }
  r.apps.forEach(a => grid.append(tile(a)));
}

async function cleanup(v) {
  v.append(h('<div class="head"><div><h1>Clean up</h1><p>What removed apps left behind. Each one says what it is; nothing goes until you press its button.</p></div></div>'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const paint = l => {
    box.innerHTML = '';
    const orphanSize = l.orphans.reduce((n, o) => n + (o.size > 1e15 ? 0 : o.size), 0);
    const items = [
      ['autoremove', 'Packages nothing needs', l.autoremove.length ? `${l.autoremove.length}: ${l.autoremove.slice(0, 6).join(', ')}${l.autoremove.length > 6 ? '…' : ''}` : 'None', l.autoremove.length, 'Remove them'],
      ['configs', 'Settings of removed packages', l.configs.length ? `${l.configs.length} left: ${l.configs.slice(0, 6).join(', ')}${l.configs.length > 6 ? '…' : ''}` : 'None', l.configs.length, 'Delete them'],
      ['orphans', 'Data of removed Flatpak apps', l.orphans.length ? `${l.orphans.map(o => o.id).slice(0, 4).join(', ')}${l.orphans.length > 4 ? '…' : ''} (${fmt.bytes(orphanSize)})` : 'None', l.orphans.length, 'Delete it'],
      ['flatpak', 'Flatpak parts nothing uses', 'Runtimes left over after removing Flatpak apps', 1, 'Remove unused'],
      ['cache', 'Downloaded package files', l.aptCache ? `${fmt.bytes(l.aptCache)} of installers apt keeps after updating` : 'Empty', l.aptCache > 0, 'Empty it'],
    ];
    for (const [id, title, sub, n, label] of items) {
      const r = h(`<div class="row"><span class="dot ${n ? 'warn' : 'ok'}"></span><div class="l"><b>${esc(title)}</b><small>${esc(sub)}</small></div></div>`);
      if (n) {
        const b = h(`<button class="btn small">${esc(label)}</button>`);
        b.onclick = async () => { b.disabled = true; b.innerHTML = '<span class="spinner" style="width:14px;height:14px"></span>Working'; try { paint(await call('cleanup', id)); toast('Cleaned', title); } catch (e) { toast('Not cleaned', String(e), true); b.disabled = false; b.textContent = label; } };
        r.append(b);
      }
      box.append(r);
    }
  };
  paint(await call('leftovers'));
}

async function settings(v) {
  v.append(h('<div class="head"><div><h1>Settings</h1><p>How Storii finds, installs and removes apps.</p></div></div>'));
  let st = await call('prefs');
  const box = h('<div class="box"></div>');
  v.append(box);
  const sw = (key, title, sub) => {
    const r = h(`<div class="row"><div class="l"><b>${esc(title)}</b><small>${esc(sub)}</small></div><button class="switch ${st.prefs[key] ? 'on' : ''}" role="switch" aria-label="${esc(title)}"></button></div>`);
    r.querySelector('.switch').onclick = async e => { const on = e.currentTarget.classList.toggle('on'); try { st = await call('setPrefs', { [key]: on }); home = null; } catch (err) { toast('Not saved', String(err), true); } };
    box.append(r);
  };
  sw('flathub', 'Show Flathub apps', 'Flathub has the newest versions of apps like Discord and OBS. Off: only Debian\'s, which update with the system.');
  sw('preferFlathub', 'Prefer Flathub when an app is in both', 'Newer versions, sandboxed. Off: Debian\'s copy, signed by Debian.');
  sw('hideProprietary', 'Hide apps that aren\'t open source', 'Steam, Discord and Spotify are proprietary, for example.');
  sw('removeData', 'Remove an app\'s folders with it', 'Ticks its settings folders in the Remove dialog (you still see them first).');
  sw('flatpakWithUpdates', 'Update Flatpak apps with the system', 'Update everything also updates your Flathub apps.');
  sw('updatesFirst', 'Open on Updates when updates are waiting', 'Storii starts on the Updates page instead of Discover.');
  const age = st.catalog ? new Date(st.catalog * 1000).toLocaleString() : 'never';
  const cat = h(`<div class="box" style="margin-top:14px;display:flex;align-items:center;gap:14px"><div style="flex:1"><b>App catalog</b><small style="display:block;color:var(--dim)">Last fetched ${esc(age)}. Fetch it again if an app you know is missing.</small></div></div>`);
  const fb = h(`<button class="btn small">${icon('refresh')}Fetch now</button>`);
  fb.onclick = async () => { fb.disabled = true; fb.innerHTML = '<span class="spinner" style="width:14px;height:14px"></span>Fetching'; const ok = await call('refresh').catch(() => false); toast(ok ? 'Catalog fetched' : 'Couldn\'t fetch the catalog', ok ? '' : 'Check the connection', !ok); home = null; fb.disabled = false; fb.innerHTML = `${icon('refresh')}Fetch now`; };
  cat.append(fb);
  v.append(cat);
}

const go = nav({ discover, categories, search: v => search(v), installed, updates, cleanup, settings });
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
document.addEventListener('keydown', e => { if (e.key === '/' && !e.target.closest('input, textarea, [contenteditable]')) { e.preventDefault(); q.focus(); } });
call('updates').then(async u => {
  const n = u.debian.length + u.flathub.length;
  document.getElementById('upd-count').textContent = n || '';
  if (n && (await call('prefs')).prefs.updatesFirst) go('updates');
}).catch(() => {});
