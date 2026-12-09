/* Decorii renderer (Torii: Prism's UI on Tauri, see shim.js) */
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const h = (html) => { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstElementChild; };
const fmtBytes = b => !b ? '' : b > 1e9 ? (b / 1e9).toFixed(1) + ' GB' : b > 1e6 ? (b / 1e6).toFixed(0) + ' MB' : (b / 1e3).toFixed(0) + ' KB';
const fmtNum = n => n >= 1e6 ? (n / 1e6).toFixed(1) + 'M' : n >= 1e3 ? (n / 1e3).toFixed(1) + 'k' : String(n || 0);
const SOURCE_NAME = { workshop: 'Steam Workshop', motionbgs: 'MotionBGs', moewalls: 'MoeWalls', waifu: 'Wallpaper Waifu' };
const SRC_NAME = { workshop: 'Workshop', motionbgs: 'MotionBGs', moewalls: 'MoeWalls', waifu: 'Wallpaper Waifu', local: 'Imported', folder: 'Wallpapers folder' };
const TYPE_NAME = { scene: 'Scene', video: 'Video', web: 'Web', image: 'Image' };

const S = {
  view: 'browse', source: 'motionbgs', filter: 'all',
  query: '', sort: 'trending', kind: '', ltype: '', lsort: 'recent',
  items: [], page: 1, hasMore: true, loading: false, token: 0,
  library: [], app: null, monitors: [], jobs: new Map(), pending: new Map(),
  target: null, // selected outputs in drawer (remembered between wallpapers, like Wallpaper Engine)
  span: false,  // one wallpaper stretched across the selected displays
  selecting: false, selected: new Set(), libList: [], // library multi-select
};

const QUICK = {
  motionbgs: ['Anime', 'Nature', 'Space', 'Cyberpunk', 'Games', 'Cars', 'Pixel art', 'Rain'],
  moewalls: ['Anime', 'Landscape', 'Pixel art', 'Fantasy', 'Games', 'Sci-fi', 'Cute'],
  waifu: ['Genshin', 'Honkai', 'Cars', 'Nature', 'Night', 'Cute', 'Fantasy'],
};

// ── boot ─────────────────────────────────────────────────────────────
(async function boot() {
  const ambient = h('<div class="ambient"></div>');
  $('.shell').prepend(ambient);
  S.ambient = ambient;
  $('.shell').insertAdjacentHTML('beforeend', '<svg width="0" height="0" style="position:absolute"><defs><linearGradient id="ringg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7cf5ff"/><stop offset="1" stop-color="#ff8ad8"/></linearGradient></defs></svg>');

  // a failed start still gets a working window (empty library) and says so
  let init = await prism.init().catch(() => null);
  if (!init || !init.state) { init = { state: { outputs: {}, favorites: [], we: 'missing' }, monitors: [], library: [] }; toast({ title: 'Decorii couldn\'t read its settings', sub: 'Try closing and opening it again', err: true }); }
  S.app = init.state; S.monitors = init.monitors; S.library = init.library;

  prism.on('state', st => { S.app = st; renderNow(); markLive(); if (S.view === 'displays') renderDisplays(); });
  prism.on('progress', onProgress);
  prism.on('library-changed', refreshLibrary);
  prism.on('steam-ready', uid => { const p = S.pending.get(uid); if (p) { S.pending.delete(uid); applyItem({ uid }, p.outputs, p.span); } });
  const setIdle = idle => {
    document.body.classList.toggle('idle', idle);
    // stop preview videos while Decorii isn't being looked at; resume when it is
    document.querySelectorAll('video').forEach(v => { if (idle) v.pause(); else if (v.src) v.play().catch(() => {}); });
  };
  prism.on('focus', f => setIdle(!f || document.hidden));
  document.addEventListener('visibilitychange', () => setIdle(document.hidden || !document.hasFocus()));
  setIdle(!document.hasFocus());

  $$('.nav').forEach(b => b.addEventListener('click', () => go(b.dataset.view, b.dataset)));
  $$('[data-win]').forEach(b => b.addEventListener('click', () => prism.win(b.dataset.win)));
  $('#btn-import').addEventListener('click', async () => { S.library = await prism.importFiles(); counts(); go('library', { filter: 'downloads' }); });

  let qt;
  $('#q').addEventListener('input', e => { clearTimeout(qt); qt = setTimeout(() => { S.query = e.target.value.trim(); reload(); }, 380); });
  document.addEventListener('keydown', e => {
    if (e.key === '/' && document.activeElement.tagName !== 'INPUT') { e.preventDefault(); $('#q').focus(); }
    if (e.key === 'Escape') { if (!$('#drawer').hidden) closeDrawer(); else $('#q').blur(); }
  });
  $('#view').addEventListener('scroll', onScroll, { passive: true });

  counts(); renderNow();
  go(S.library.length ? 'library' : 'browse', S.library.length ? { filter: 'all' } : { source: 'workshop' });
})();

function go(view, d = {}) {
  if (S.selecting && (view !== 'library' || (d.filter && d.filter !== S.filter))) { S.selecting = false; S.selected.clear(); }
  S.view = view;
  if (view !== 'library') $('#view').classList.remove('selecting');
  setTimeout(paintSelectBar);
  if (d.source) S.source = d.source;
  if (d.filter) S.filter = d.filter;
  $$('.nav').forEach(b => b.classList.toggle('on', b.dataset.view === view && (view === 'browse' ? b.dataset.source === S.source : view === 'library' ? b.dataset.filter === S.filter : true)));
  $('.search').style.visibility = view === 'browse' || view === 'library' ? '' : 'hidden';
  $('#btn-import').style.display = view === 'library' ? '' : 'none';
  S.query = ''; $('#q').value = '';
  $('#q').placeholder = view === 'browse' ? `Search ${(SOURCE_NAME)[S.source]}…` : 'Search your library…';
  renderChips();
  reload();
}

function reload() {
  const v = $('#view');
  v.scrollTop = 0;
  v.classList.remove('view-in'); void v.offsetWidth; v.classList.add('view-in');
  if (S.view === 'browse') return loadBrowse(true);
  if (S.view === 'library') return renderLibrary();
  if (S.view === 'displays') return renderDisplays();
  if (S.view === 'settings') return renderSettings();
}

// ── chips ────────────────────────────────────────────────────────────
function renderChips() {
  const c = $('#chips');
  c.innerHTML = '';
  const add = (label, on, fn) => { const b = h(`<button class="chip ${on ? 'on' : ''}">${esc(label)}</button>`); b.onclick = () => { fn(); renderChips(); }; c.append(b); };
  const sep = () => c.append(h('<i class="chip-sep"></i>'));
  if (S.view === 'browse' && S.source === 'workshop') {
    [['trending', 'Trending'], ['popular', 'All-time'], ['top', 'Top rated'], ['recent', 'Newest']].forEach(([k, l]) => add(l, S.sort === k, () => { S.sort = k; reload(); }));
    sep();
    [['', 'All'], ['scene', 'Scene'], ['video', 'Video'], ['web', 'Web']].forEach(([k, l]) => add(l, S.kind === k, () => { S.kind = k; reload(); }));
  } else if (S.view === 'browse') {
    add('Latest', !S.query, () => { S.query = ''; $('#q').value = ''; reload(); });
    QUICK[S.source].forEach(t => add(t, S.query.toLowerCase() === t.toLowerCase(), () => { S.query = t; $('#q').value = t; reload(); }));
  } else if (S.view === 'library') {
    [['', 'All types'], ['scene', 'Scene'], ['video', 'Video'], ['web', 'Web'], ['image', 'Image']].forEach(([k, l]) => add(l, S.ltype === k, () => { S.ltype = k; renderLibrary(); }));
    sep();
    [['recent', 'Recent'], ['name', 'A–Z']].forEach(([k, l]) => add(l, S.lsort === k, () => { S.lsort = k; renderLibrary(); }));
  }
}

// ── browse ───────────────────────────────────────────────────────────
async function loadBrowse(fresh) {
  const v = $('#view');
  const token = fresh ? ++S.token : S.token;
  if (fresh) {
    S.items = []; S.page = 1; S.hasMore = true;
    v.innerHTML = '';
    v.append(h('<div class="more"><div class="spinner"></div></div>'));
  }
  if (S.loading && !fresh) return;
  S.loading = true;
  try {
    const r = await prism.browse({ source: S.source, query: S.query, page: S.page, sort: S.sort, kind: S.kind });
    if (token !== S.token) return;
    const known = new Set(S.items.map(i => i.uid));
    const add = r.items.filter(i => !known.has(i.uid));
    S.items.push(...add);
    S.hasMore = r.hasMore && add.length > 0;
    if (fresh) {
      v.innerHTML = '';
      if (!S.items.length) { v.append(emptyState('', 'Nothing found', 'Try another search or filter.')); return; }
      if (S.source === 'workshop') v.append(weNotice());
      if (!S.query) v.append(hero(S.items.slice(0, 5)));
      v.append(h(`<div class="head"><div><h1>${esc(S.query ? `“${S.query}”` : SOURCE_NAME[S.source])}</h1><p>${esc(subtitle())}</p></div></div>`));
      v.append(h('<div class="grid" id="grid"></div>'));
      v.append(h('<div class="more" id="more"></div>'));
    }
    const grid = $('#grid');
    add.forEach((it, i) => grid.append(card(it, i)));
    $('#more').innerHTML = S.hasMore ? '<div class="spinner"></div>' : '';
    S.page++;
  } catch (e) {
    if (token !== S.token) return;
    if (fresh) { v.innerHTML = ''; v.append(emptyState('🌧️', 'Could not reach the site', e.message.replace(/^Error invoking remote method '\w+': (Error: )?/, ''))); }
    else toast({ title: 'Loading more failed', sub: e.message, err: true });
  } finally { if (token === S.token) S.loading = false; }
  if (S.hasMore) onScroll();
}

function subtitle() {
  if (S.source === 'workshop') return 'Wallpaper Engine\'s Workshop. Videos play live; scenes and web wallpapers show their preview. Subscribe in Steam to download.';
  if (S.source === 'motionbgs') return 'Free 4K and HD video wallpapers.';
  if (S.source === 'waifu') return 'Free anime, game and car video wallpapers, most of them 4K.';
  return 'Free anime, game and pixel art video wallpapers.';
}

function onScroll() {
  const v = $('#view');
  if (S.view !== 'browse' || !S.hasMore || S.loading) return;
  if (v.scrollTop + v.clientHeight > v.scrollHeight - 700) loadBrowse(false);
}

function hero(items) {
  let idx = 0, timer;
  const el = h(`<div class="hero"><img alt=""><div class="hero-body"><h2></h2><div class="meta"></div><div class="btns"></div></div><div class="hero-dots">${items.map(() => '<i></i>').join('')}</div></div>`);
  const show = i => {
    idx = i;
    const it = items[i];
    $('img', el).src = it.thumb;
    const old = $('video', el); if (old) old.remove();
    if (it.previewVideo) {
      const vid = h('<video muted loop playsinline autoplay></video>');
      vid.src = it.previewVideo;
      vid.oncanplay = () => vid.classList.add('ready');
      $('img', el).after(vid);
    }
    $('h2', el).textContent = it.title;
    $('.meta', el).innerHTML = badges(it);
    const btns = $('.btns', el);
    btns.innerHTML = '';
    btns.append(actionButton(it, true));
    const d = h('<button class="btn btn-glass">Details</button>');
    d.onclick = e => { e.stopPropagation(); openDrawer(it); };
    btns.append(d);
    $$('.hero-dots i', el).forEach((d2, j) => d2.classList.toggle('on', j === i));
    setAmbient(it.thumb);
  };
  $$('.hero-dots i', el).forEach((d, j) => d.onclick = e => { e.stopPropagation(); show(j); restart(); });
  el.onclick = () => openDrawer(items[idx]);
  const restart = () => { clearInterval(timer); timer = setInterval(() => { if (!document.body.classList.contains('idle') && el.isConnected && $('#drawer').hidden) show((idx + 1) % items.length); else if (!el.isConnected) clearInterval(timer); }, 9000); };
  show(0); restart();
  return el;
}

function badges(it) {
  const b = [];
  if (it.type && TYPE_NAME[it.type]) b.push(`<span class="badge">${TYPE_NAME[it.type]}</span>`);
  if (it.quality) b.push(`<span class="badge q">${esc(it.quality)}</span>`);
  if (it.subs) b.push(`<span class="badge">♥ ${fmtNum(it.subs)}</span>`);
  if (it.size) b.push(`<span class="badge">${fmtBytes(it.size)}</span>`);
  if (it.installed && it.source !== 'local') b.push('<span class="badge ok">In library</span>');
  return b.join('');
}

// ── cards ────────────────────────────────────────────────────────────
function isLive(uid) { return S.app && Object.values(S.app.outputs).some(o => o.uid === uid); }
function isFav(uid) { return S.app && S.app.favorites.includes(uid); }

function card(it, i = 0) {
  const el = h(`<div class="card ${isLive(it.uid) ? 'live' : ''}" style="--i:${Math.min(i, 20)}" data-uid="${esc(it.uid)}">
    <div class="media"><img alt="" loading="lazy" decoding="async"><div class="shimmer"></div></div>
    <div class="tl">${it.quality ? `<span class="badge q">${esc(it.quality)}</span>` : ''}${it.type && it.source === 'workshop' ? `<span class="badge">${esc(TYPE_NAME[it.type] || it.type)}</span>` : ''}${isLive(it.uid) ? '<span class="badge ok live-tag"><i class="dot"></i>Live</span>' : ''}</div>
    <div class="tr ${isFav(it.uid) ? 'keep' : ''}">${localOf(it) ? '<button class="icon-btn del" data-act="del" title="Delete wallpaper"><span class="ic ic-trash"></span></button>' : ''}<button class="icon-btn ${isFav(it.uid) ? 'fav' : ''}" data-act="fav" title="Favorite"><span class="ic ${isFav(it.uid) ? 'ic-heart-f' : 'ic-heart'}"></span></button></div>
    <div class="pick"><span class="ic ic-check"></span></div>
    <div class="info"><div class="t"><b>${esc(it.title)}</b><small>${esc(cardSub(it))}</small></div></div>
  </div>`);
  const img = $('img', el);
  img.onload = () => img.classList.add('ok');
  img.onerror = () => { img.classList.add('ok'); img.style.opacity = 0; };
  img.src = it.thumb || '';
  $('.info', el).append(actionButton(it, false));
  $('[data-act=fav]', el).onclick = async e => { e.stopPropagation(); S.app = await prism.favorite(it.uid); counts(); refreshCard(it); };
  let hoverT;
  el.onmouseenter = () => {
    hoverT = setTimeout(() => {
      setAmbient(it.thumb);
      if (!it.previewVideo || $('video', el)) return;
      const v = h('<video muted loop playsinline autoplay preload="auto"></video>');
      v.src = it.previewVideo;
      v.oncanplay = () => v.classList.add('ready');
      $('.media', el).append(v);
    }, 220);
  };
  el.onmouseleave = () => { clearTimeout(hoverT); const v = $('video', el); if (v) { v.classList.remove('ready'); setTimeout(() => { v.pause(); v.removeAttribute('src'); v.load(); v.remove(); }, 400); } };
  const del = $('[data-act=del]', el);
  if (del) del.onclick = e => { e.stopPropagation(); removeItems([localOf(it)]); };
  if (S.selected.has(it.uid)) el.classList.add('picked');
  el.onclick = () => {
    if (!S.selecting) return openDrawer(it);
    if (!localOf(it)) return;
    S.selected.has(it.uid) ? S.selected.delete(it.uid) : S.selected.add(it.uid);
    el.classList.toggle('picked', S.selected.has(it.uid));
    paintSelectBar();
  };
  const job = S.jobs.get(it.uid);
  if (job) paintRing(el, job);
  return el;
}

function cardSub(it) {
  const parts = [SRC_NAME[it.source] || it.source];
  if (it.tags && it.tags.length) parts.push(it.tags.filter(t => !TYPE_NAME[t.toLowerCase()]).slice(0, 2).join(', '));
  return parts.filter(Boolean).join(' · ');
}

function localOf(it) { return (S.library || []).find(l => l.uid === it.uid); }
function ready(it) { return !!(it.file || it.dir || localOf(it)); }

function actionButton(it, big) {
  const has = ready(it);
  const steam = it.source === 'workshop' && !has;
  let el;
  if (big) {
    el = h(`<button class="btn btn-prism"><span class="ic ${has ? 'ic-play' : 'ic-down'}"></span>${has ? 'Set as wallpaper' : 'Download & set'}</button>`);
  } else {
    el = h(`<button class="go ${has ? '' : 'dl'}" title="${has ? 'Set as wallpaper' : 'Download & set'}"><span class="ic ${has ? 'ic-play' : 'ic-down'}"></span></button>`);
  }
  el.onclick = e => { e.stopPropagation(); setWallpaper(it, null); };
  return el;
}

function refreshCard(it) {
  $$(`.card[data-uid="${CSS.escape(it.uid)}"]`).forEach(old => {
    const full = S.items.find(x => x.uid === it.uid) || localOf(it) || it;
    const n = card(full, 0);
    n.style.animation = 'none';
    old.replaceWith(n);
  });
}

function markLive() {
  $$('.card').forEach(c => {
    const live = isLive(c.dataset.uid);
    if (live !== c.classList.contains('live')) {
      const it = S.items.find(x => x.uid === c.dataset.uid) || localOf({ uid: c.dataset.uid });
      if (it) refreshCard(it);
    }
  });
}

function setAmbient(url) {
  if (!url) return;
  S.ambient.style.backgroundImage = `url("${String(url).replace(/["\\\n]/g, encodeURIComponent)}")`;
  S.ambient.classList.add('on');
}

// ── set wallpaper flow ───────────────────────────────────────────────
async function setWallpaper(it, outputs, span = false) {
  if (ready(it)) return applyItem(localOf(it) || it, outputs, span);
  S.pending.set(it.uid, { outputs, span });
  try {
    const r = await prism.download(it);
    if (r && r.installed) { S.pending.delete(it.uid); await refreshLibrary(); applyItem(localOf(it) || it, outputs, span); }

  } catch (e) {
    S.pending.delete(it.uid);
    toast({ title: 'Download failed', sub: cleanErr(e), err: true });
  }
}

async function applyItem(it, outputs, span = false) {
  const full = localOf(it) || it;
  try {
    S.app = await prism.apply({ item: full, outputs, span });
    const where = outputs && outputs.length ? outputs.join(', ') : 'all displays';
    toast({ title: full.title || 'Wallpaper set', sub: span ? `Spanned across ${where}` : `Live on ${where}`, thumb: full.thumb, ttl: 3200 });
  } catch (e) {
    toast({ title: 'Could not set wallpaper', sub: cleanErr(e), err: true });
  }
  renderNow(); markLive();
}

function cleanErr(e) { return String(e.message || e).replace(/^Error invoking remote method '\w+': (Error: )?/, ''); }

async function refreshLibrary() {
  S.library = await prism.library();
  counts();
  S.items.forEach(i => { if (localOf(i)) i.installed = true; });
  if (S.view === 'library') renderLibrary();
  // finish pending web downloads
  for (const [uid, p] of S.pending) {
    const l = localOf({ uid });
    if (l && l.source !== 'workshop') { S.pending.delete(uid); applyItem(l, p.outputs, p.span); }
  }
}

function onProgress(j) {
  const prev = S.jobs.get(j.uid);
  if (['done', 'error', 'cancelled'].includes(j.state)) S.jobs.delete(j.uid); else S.jobs.set(j.uid, j);
  $$(`.card[data-uid="${CSS.escape(j.uid)}"]`).forEach(c => paintRing(c, j));
  const tid = 'job-' + j.uid;
  let t = document.getElementById(tid);
  if (j.state === 'error') { if (t) t.remove(); toast({ title: j.title, sub: j.error || 'Failed', err: true, thumb: j.thumb }); S.pending.delete(j.uid); return; }
  if (j.state === 'cancelled') { if (t) dismiss(t); S.pending.delete(j.uid); return; }
  if (j.state === 'done') { if (t) { $('small', t).textContent = 'Ready'; $('.bar i', t).style.width = '100%'; setTimeout(() => dismiss(t), 1200); } return; }
  if (!t) {
    t = toast({ id: tid, title: j.title, sub: '', thumb: j.thumb, ttl: 0, bar: true, cancel: () => prism.cancel(j.uid) });
  }
  const pct = j.total ? Math.round(j.received / j.total * 100) : 0;
  $('small', t).textContent = j.state === 'steam' ? 'Queued in Steam…' : j.state === 'resolving' ? 'Starting…' : j.state === 'finishing' ? 'Finishing…' : `${pct}% · ${fmtBytes(j.received)}${j.total ? ' of ' + fmtBytes(j.total) : ''}`;
  $('.bar', t).classList.toggle('ind', !j.total || j.state !== 'downloading');
  $('.bar i', t).style.width = pct + '%';
  void prev;
}

function paintRing(el, j) {
  let r = $('.ring', el);
  if (['done', 'error', 'cancelled'].includes(j.state)) { if (r) r.remove(); return; }
  if (!r) { r = h('<div class="ring"><svg viewBox="0 0 60 60"><circle class="bg" cx="30" cy="30" r="25"/><circle class="fg" cx="30" cy="30" r="25" stroke-dasharray="157" stroke-dashoffset="157"/></svg><span></span></div>'); $('.media', el).append(r); }
  const pct = j.total ? j.received / j.total : 0;
  $('.fg', r).style.strokeDashoffset = String(157 * (1 - (j.state === 'steam' ? .08 : pct)));
  $('span', r).textContent = j.state === 'steam' ? 'Steam' : j.total ? Math.round(pct * 100) + '%' : '…';
}

// ── library ──────────────────────────────────────────────────────────
function counts() {
  const L = S.library || [];
  $('#cnt-all').textContent = L.length || '';
  $('#cnt-ws').textContent = L.filter(i => i.source === 'workshop').length || '';
  $('#cnt-dl').textContent = L.filter(i => i.source !== 'workshop').length || '';
  $('#cnt-fav').textContent = (S.app && S.app.favorites && S.app.favorites.length) || '';
}

function renderLibrary() {
  const v = $('#view');
  let L = (S.library || []).slice();
  if (S.filter === 'workshop') L = L.filter(i => i.source === 'workshop');
  if (S.filter === 'downloads') L = L.filter(i => i.source !== 'workshop');
  if (S.filter === 'favorites') L = L.filter(i => isFav(i.uid));
  if (S.ltype) L = L.filter(i => i.type === S.ltype);
  if (S.query) { const q = S.query.toLowerCase(); L = L.filter(i => (i.title + ' ' + (i.tags || []).join(' ')).toLowerCase().includes(q)); }
  if (S.lsort === 'name') L.sort((a, b) => a.title.localeCompare(b.title));
  const title = { all: 'Your library', workshop: 'Workshop subscriptions', downloads: 'Wallpapers folder', favorites: 'Favorites' }[S.filter];
  v.innerHTML = '';
  v.classList.toggle('selecting', S.selecting);
  S.libList = L;
  const head = h(`<div class="head"><div><h1>${title}</h1><p>${L.length} wallpaper${L.length === 1 ? '' : 's'}${S.filter === 'downloads' ? ' · ~/Wallpapers: drop files in and they show up here' : S.filter === 'workshop' || S.filter === 'all' ? ' · Downloads go to ~/Wallpapers · Workshop items come from Steam' : ''}</p></div></div>`);
  if (L.length) {
    const sel = h(`<button class="tbtn sel-toggle ${S.selecting ? 'on' : ''}"><span class="ic ic-check"></span>${S.selecting ? 'Done' : 'Select'}</button>`);
    sel.onclick = () => { S.selecting = !S.selecting; S.selected.clear(); renderLibrary(); paintSelectBar(); };
    head.append(sel);
  }
  v.append(head);
  if (!L.length) {
    const msg = S.filter === 'favorites' ? ['', 'No favorites yet', 'Tap the heart on any wallpaper.'] : ['', 'Nothing here yet', 'Find wallpapers under Discover (MotionBGs, MoeWalls, Wallpaper Waifu, Steam Workshop), or import your own files.'];
    v.append(emptyState(...msg));
    return;
  }
  const grid = h('<div class="grid"></div>');
  // render in chunks so 300+ items stay snappy
  let i = 0;
  const chunk = () => { const end = Math.min(i + 48, L.length); for (; i < end; i++) grid.append(card(L[i], i % 48)); if (i < L.length) requestIdleCallback(chunk); };
  chunk();
  v.append(grid);
}

// ── deleting wallpapers ──────────────────────────────────────────────
function paintSelectBar() {
  let bar = $('#selbar');
  if (!S.selecting || S.view !== 'library') { if (bar) bar.remove(); return; }
  if (!bar) { bar = h('<div class="selbar glass" id="selbar"></div>'); document.body.append(bar); }
  const n = S.selected.size;
  bar.innerHTML = `<b>${n} selected</b><button class="tbtn" data-a="all">Select all ${S.libList.length}</button><button class="tbtn" data-a="none">Clear</button><button class="btn btn-danger" data-a="del" ${n ? '' : 'disabled'}><span class="ic ic-trash"></span>Delete${n ? ' ' + n : ''}</button>`;
  $('[data-a=all]', bar).onclick = () => { S.libList.forEach(i => S.selected.add(i.uid)); $$('.card').forEach(c => c.classList.toggle('picked', S.selected.has(c.dataset.uid))); paintSelectBar(); };
  $('[data-a=none]', bar).onclick = () => { S.selected.clear(); $$('.card.picked').forEach(c => c.classList.remove('picked')); paintSelectBar(); };
  $('[data-a=del]', bar).onclick = () => removeItems(S.library.filter(i => S.selected.has(i.uid)), () => { S.selected.clear(); S.selecting = false; paintSelectBar(); });
}

async function removeItems(items, after) {
  items = items.filter(Boolean);
  if (!items.length) return;
  const ws = items.filter(i => i.source === 'workshop' && i.uid.startsWith('ws:')).length;
  const what = items.length === 1 ? `“${items[0].title}”` : `${items.length} wallpapers`;
  const note = ws ? `\n\n${ws === items.length ? 'It' : ws + ' of them'} will also be unsubscribed in Steam so ${ws === 1 ? 'it doesn’t' : 'they don’t'} come back.` : '';
  if (!confirm(`Delete ${what}? This removes the files from your PC.${note}`)) return;
  const t = toast({ title: `Deleting ${what}…`, ttl: 0 });
  try {
    const r = await prism.remove(items);
    S.library = r.library;
    if (t) t.remove();
    toast({ title: items.length === 1 ? 'Deleted' : `Deleted ${items.length} wallpapers`, sub: r.errors.length ? r.errors.join('\n') : ws && !r.unsubscribed ? 'Files removed, but Steam wasn’t reachable to unsubscribe (it may re-download them)' : items.length === 1 ? items[0].title : '', err: !!r.errors.length, ttl: 4000 });
  } catch (e) { if (t) t.remove(); toast({ title: 'Delete failed', sub: cleanErr(e), err: true }); }
  if (after) after();
  counts();
  if (S.view === 'library') renderLibrary(); else items.forEach(refreshCard);
}

function emptyState(_icon, title, text) {
  return h(`<div class="empty-state"><h3>${esc(title)}</h3><p>${esc(text)}</p></div>`);
}

// Workshop downloads need Wallpaper Engine on the Steam account: say so before anyone subscribes
function weNotice() {
  const we = S.app.we;
  if (we === 'installed') return h('<div class="notice ok"><div class="l"><b>Wallpaper Engine found</b><small>Subscribe to a wallpaper in Steam and Decorii sets it when the download is done.</small></div></div>');
  const n = h(`<div class="notice"><div class="l"><b>${we === 'nosteam' ? 'Steam isn\'t set up yet' : 'Wallpaper Engine isn\'t installed'}</b><small>${we === 'nosteam'
    ? 'Workshop wallpapers download through Steam. Install Steam from Storii and log in, or use the free sources on the left.'
    : 'Steam only downloads Workshop wallpapers for accounts that have Wallpaper Engine installed. Get it on Steam, or use MotionBGs, MoeWalls and Wallpaper Waifu: they\'re free.'}</small></div></div>`);
  if (we === 'missing') { const b = h('<button class="btn btn-glass btn-sm">Open in Steam</button>'); b.onclick = () => prism.openExternal('steam://store/431960'); n.append(b); }
  return n;
}

// ── now playing (sidebar) ────────────────────────────────────────────
function renderNow() {
  const el = $('#now');
  if (!S.app) return;
  el.innerHTML = '<div class="now-label">Now playing</div>';
  for (const m of S.monitors) {
    const o = S.app.outputs[m.name];
    const c = h(`<div class="now-card"><div class="th">${o && o.thumb ? `<img src="${esc(o.thumb)}" alt="">` : ''}</div>
      <div class="tx"><b>${o ? esc(o.title) : 'Nothing set'}</b><small>${o ? `<i class="dot ${o.running ? '' : 'off'}"></i>` : ''}${esc(m.name)}</small></div></div>`);
    c.onclick = () => go('displays');
    el.append(c);
  }
}

// ── drawer ───────────────────────────────────────────────────────────
async function openDrawer(it) {
  const d = $('#drawer');
  const full = localOf(it) ? { ...it, ...localOf(it) } : it;
  const names = S.monitors.map(m => m.name);
  S.target = (S.target || []).filter(n => names.includes(n));
  if (!S.target.length) S.target = names;
  d.innerHTML = '';
  const p = h(`<div class="panel">
    <div class="pv"><img alt="" src="${esc(full.thumb)}"><button class="icon-btn x" title="Close"><span class="ic ic-x"></span></button></div>
    <div class="body">
      <h2>${esc(full.title)}</h2>
      <div class="sub"><span>${esc(SRC_NAME[full.source] || '')}</span>${badges(full)}</div>
      ${full.tags && full.tags.length ? `<div class="tags">${full.tags.slice(0, 14).map(t => `<span class="tag">${esc(t)}</span>`).join('')}</div>` : ''}
      <!-- Torii: one wallpaper covers every display for now, so no per-display picker (kept hidden: the code still fills it) -->
      <div class="sec" hidden>Displays</div>
      <div class="mons" id="mons" hidden></div>
      <div class="span-row" id="spanrow" hidden></div>
      <div class="sec">Actions</div>
      <div class="actions" id="acts"></div>
      <div id="extra"></div>
    </div></div>`);
  d.append(p);
  d.hidden = false;
  d.classList.remove('closing');
  d.onclick = e => { if (e.target === d) closeDrawer(); };
  $('.x', p).onclick = closeDrawer;
  setAmbient(full.thumb);

  const pvSrc = full.previewVideo || '';
  if (pvSrc) { const v = h('<video muted loop playsinline autoplay></video>'); v.src = pvSrc; v.oncanplay = () => v.classList.add('ready'); $('.pv img', p).after(v); }

  $$('.tag', p).forEach(t => t.onclick = () => {
    closeDrawer();
    if (S.view === 'library') { S.query = t.textContent; $('#q').value = S.query; renderLibrary(); }
    else { S.query = t.textContent; $('#q').value = S.query; reload(); }
  });

  renderMonPicker($('#mons', p), full);
  const acts = $('#acts', p);
  const has = ready(full);
  const main = h(`<button class="btn btn-prism"><span class="ic ${has ? 'ic-play' : 'ic-down'}"></span>${has ? 'Set as wallpaper' : 'Download & set'}</button>`);
  main.onclick = () => {
    const span = S.span && S.target.length >= 2;
    setWallpaper(full, span ? [...S.target] : (S.target.length === S.monitors.length ? null : S.target), span);
    closeDrawer();
  };
  acts.append(main);
  const fav = h(`<button class="btn btn-glass" title="Favorite"><span class="ic ${isFav(full.uid) ? 'ic-heart-f' : 'ic-heart'}" style="${isFav(full.uid) ? 'color:#ff8ad8' : ''}"></span></button>`);
  fav.onclick = async () => { S.app = await prism.favorite(full.uid); counts(); refreshCard(full); $('.ic', fav).className = 'ic ' + (isFav(full.uid) ? 'ic-heart-f' : 'ic-heart'); $('.ic', fav).style.color = isFav(full.uid) ? '#ff8ad8' : ''; };
  acts.append(fav);
  if (full.page) { const b = h('<button class="btn btn-glass" title="Open page"><span class="ic ic-ext"></span></button>'); b.onclick = () => full.source === 'workshop' ? prism.openSteam(full.remoteId) : prism.openExternal(full.page); acts.append(b); }
  if (full.dir || full.file) { const b = h('<button class="btn btn-glass" title="Show files"><span class="ic ic-folder"></span></button>'); b.onclick = () => prism.showFolder(full); acts.append(b); }
  if (localOf(full)) {
    const b = h('<button class="btn btn-danger" title="Delete this wallpaper"><span class="ic ic-trash"></span>Delete</button>');
    b.onclick = () => removeItems([localOf(full)], () => closeDrawer());
    acts.append(b);
  }

  const extra = $('#extra', p);
  if (full.source === 'workshop' && !has) {
    extra.append(h('<div class="note">Opens this item in Steam: click <b>Subscribe</b> there (needs Wallpaper Engine on your Steam account). Decorii sets it as soon as Steam has downloaded it.</div>'));
  }
  if (full.type === 'scene' || full.type === 'web') {
    extra.append(h('<div class="note">Scene and web wallpapers need Wallpaper Engine&#39;s renderer to run live. Torii shows the item&#39;s preview instead (animated previews still move).</div>'));
  }
  if (full.dir) {
    const pr = await prism.properties(full);
    if (pr.description) { extra.append(h('<div class="sec">About</div>')); extra.append(h(`<div class="desc">${esc(pr.description.replace(/\[\/?[a-z0-9=*]+\]/gi, ''))}</div>`)); }
    const keys = Object.entries(pr.schema).filter(([, s]) => ['slider', 'bool', 'color', 'combo'].includes(s.type) && s.text && !/^ui_/i.test(s.text));
    if (keys.length) {
      extra.append(h('<div class="sec">Customize</div>'));
      const box = h('<div class="props"></div>');
      const values = { ...pr.values };
      let saveT;
      const save = () => { clearTimeout(saveT); saveT = setTimeout(async () => { S.app = await prism.setProperties({ item: full, values }); }, 450); };
      for (const [k, s] of keys) {
        const label = esc(String(s.text).replace(/<[^>]+>/g, ''));
        const cur = values[k] ?? s.value;
        let row;
        if (s.type === 'slider') {
          row = h(`<div class="prop"><label>${label}</label><input type="range" min="${s.min ?? 0}" max="${s.max ?? 100}" step="${s.step ?? (s.fraction ? 0.01 : 1)}" value="${cur}"><span class="val"></span></div>`);
          const r = $('input', row), val = $('.val', row);
          const paint = () => { val.textContent = (+r.value).toFixed(s.fraction ? 2 : 0); r.style.setProperty('--p', ((r.value - r.min) / (r.max - r.min) * 100) + '%'); };
          paint();
          r.oninput = () => { paint(); values[k] = r.value; save(); };
        } else if (s.type === 'bool') {
          const on = cur === true || cur === 'true' || cur === 1;
          row = h(`<div class="prop"><label>${label}</label><button class="switch ${on ? 'on' : ''}"></button></div>`);
          const sw = $('.switch', row);
          sw.onclick = () => { sw.classList.toggle('on'); values[k] = sw.classList.contains('on') ? '1' : '0'; save(); };
        } else if (s.type === 'color') {
          const rgb = String(cur).split(/\s+/).map(Number);
          const hex = '#' + rgb.slice(0, 3).map(x => Math.round((x > 1 ? x / 255 : x) * 255).toString(16).padStart(2, '0')).join('');
          row = h(`<div class="prop"><label>${label}</label><input type="color" value="${hex}"></div>`);
          $('input', row).oninput = e => { const x = e.target.value; values[k] = [1, 3, 5].map(i => (parseInt(x.substr(i, 2), 16) / 255).toFixed(3)).join(' '); save(); };
        } else if (s.type === 'combo') {
          row = h(`<div class="prop"><label>${label}</label><select class="sel">${(s.options || []).map(o => `<option value="${esc(o.value)}" ${String(o.value) === String(cur) ? 'selected' : ''}>${esc(o.label)}</option>`).join('')}</select></div>`);
          $('select', row).onchange = e => { values[k] = e.target.value; save(); };
        }
        if (row) box.append(row);
      }
      extra.append(box);
    }
  }
}

function renderMonPicker(box, it) {
  const mons = S.monitors;
  if (!mons.length) { box.innerHTML = '<div class="empty-state" style="padding:30px">No displays found</div>'; return; }
  const minX = Math.min(...mons.map(m => m.x)), minY = Math.min(...mons.map(m => m.y));
  const maxX = Math.max(...mons.map(m => m.x + m.width / m.scale)), maxY = Math.max(...mons.map(m => m.y + m.height / m.scale));
  const W = box.clientWidth || 500, H = box.clientHeight || 130, pad = 16;
  const k = Math.min((W - pad * 2) / (maxX - minX), (H - pad * 2) / (maxY - minY));
  const offX = (W - (maxX - minX) * k) / 2, offY = (H - (maxY - minY) * k) / 2;
  box.innerHTML = '';
  for (const m of mons) {
    const el = h(`<div class="mon ${S.target.includes(m.name) ? 'sel' : ''}" style="left:${offX + (m.x - minX) * k + 3}px;top:${offY + (m.y - minY) * k + 3}px;width:${m.width / m.scale * k - 6}px;height:${m.height / m.scale * k - 6}px">
      <img src="${esc(it.thumb)}" alt=""><div class="chk"><span class="ic ic-check"></span></div><span><b>${esc(m.name)}</b><em>${m.width}×${m.height}·${m.refresh}Hz</em></span></div>`);
    el.onclick = () => {
      const on = S.target.includes(m.name);
      if (on && S.target.length === 1) return;
      S.target = on ? S.target.filter(n => n !== m.name) : [...S.target, m.name];
      el.classList.toggle('sel', !on);
      renderSpanRow(it);
    };
    box.append(el);
  }
  renderSpanRow(it);
}

// Separate = same wallpaper on each selected display; Span = one image across them (Wallpaper Engine's span mode)
function renderSpanRow(it) {
  const row = $('#spanrow');
  if (!row) return;
  row.innerHTML = '';
  if (S.monitors.length < 2) return;
  const multi = S.target.length >= 2;
  const seg = h(`<div class="seg"><button data-v="0">Separate</button><button data-v="1">Span across</button></div>`);
  $$('button', seg).forEach(b => {
    const v = b.dataset.v === '1';
    b.classList.toggle('on', (S.span && multi) === v);
    b.disabled = v && !multi;
    b.onclick = () => { if (v && !multi) return; S.span = v; renderSpanRow(it); updateMonPreview(it); };
  });
  const hint = h(`<small>${!multi ? 'Pick both displays to span one wallpaper across them' : S.span ? 'One wallpaper stretched across ' + S.target.join(' + ') : 'Each selected display shows the whole wallpaper'}</small>`);
  row.append(seg, hint);
  updateMonPreview(it);
}

// In span mode each display thumbnail shows its slice of the image
function updateMonPreview(it) {
  const box = $('#mons');
  if (!box) return;
  const span = S.span && S.target.length >= 2;
  const els = $$('.mon', box);
  const sel = S.monitors.filter(m => S.target.includes(m.name));
  const minX = Math.min(...sel.map(m => m.x)), maxX = Math.max(...sel.map(m => m.x + m.width / m.scale));
  const minY = Math.min(...sel.map(m => m.y)), maxY = Math.max(...sel.map(m => m.y + m.height / m.scale));
  S.monitors.forEach((m, i) => {
    const img = els[i] && $('img', els[i]);
    if (!img) return;
    if (span && S.target.includes(m.name)) {
      const W = maxX - minX, H = maxY - minY, w = m.width / m.scale, hh = m.height / m.scale;
      img.style.objectFit = 'none';
      img.style.width = (W / w * 100) + '%'; img.style.height = (H / hh * 100) + '%';
      img.style.left = (-(m.x - minX) / w * 100) + '%'; img.style.top = (-(m.y - minY) / hh * 100) + '%';
      img.style.objectFit = 'cover';
    } else {
      img.style.cssText = '';
    }
  });
}

function closeDrawer() {
  const d = $('#drawer');
  if (d.hidden) return;
  d.classList.add('closing');
  setTimeout(() => { d.hidden = true; d.innerHTML = ''; d.classList.remove('closing'); }, 280);
}

// ── displays ─────────────────────────────────────────────────────────
async function renderDisplays() {
  const v = $('#view');
  S.monitors = await prism.monitors();
  const keepScroll = v.scrollTop;
  v.innerHTML = '';
  v.append(h('<div class="head"><div><h1>Displays</h1><p>What is playing on each screen. Wallpapers keep running after you close Decorii, and come back when you log in.</p></div><div class="spacer"></div></div>'));
  const head = $('.head', v);
  const rb = h('<button class="btn btn-glass btn-sm"><span class="ic ic-refresh"></span>Restart all</button>');
  rb.onclick = async () => { await prism.restore(); toast({ title: 'Restarted wallpapers', ttl: 2000 }); };
  const sb = h('<button class="btn btn-ghost btn-sm btn-danger"><span class="ic ic-stop"></span>Stop all</button>');
  sb.onclick = async () => { S.app = await prism.stop(); renderDisplays(); renderNow(); markLive(); };
  head.append(rb, sb);

  const rt = h('<button class="btn btn-glass btn-sm"><span class="ic ic-refresh"></span>Redo colors</button>');
  rt.onclick = retheme;
  head.insertBefore(rt, rb);

  const lay = h('<div class="layout glass"></div>');
  v.append(lay);
  v.append(screensBox());
  const mons = S.monitors;
  requestAnimationFrame(() => {
    if (!mons.length) return;
    const minX = Math.min(...mons.map(m => m.x)), minY = Math.min(...mons.map(m => m.y));
    const maxX = Math.max(...mons.map(m => m.x + m.width / m.scale)), maxY = Math.max(...mons.map(m => m.y + m.height / m.scale));
    const W = lay.clientWidth, H = lay.clientHeight, pad = 34;
    const k = Math.min((W - pad * 2) / (maxX - minX), (H - pad * 2) / (maxY - minY));
    const offX = (W - (maxX - minX) * k) / 2, offY = (H - (maxY - minY) * k) / 2;
    for (const m of mons) {
      const o = S.app.outputs[m.name];
      lay.append(h(`<div class="mon ${o ? 'sel' : ''}" style="left:${offX + (m.x - minX) * k + 6}px;top:${offY + (m.y - minY) * k + 6}px;width:${m.width / m.scale * k - 12}px;height:${m.height / m.scale * k - 12}px">
        ${o && o.thumb ? `<img src="${esc(o.thumb)}" alt="">` : ''}<span><b>${esc(m.name)}</b><em>${m.width}×${m.height} · ${m.refresh} Hz</em></span></div>`));
    }
  });

  for (const m of mons) {
    const o = S.app.outputs[m.name];
    const row = h(`<div class="out-row">${o && o.thumb ? `<img src="${esc(o.thumb)}" alt="">` : '<div class="ph"></div>'}
      <div class="l"><b>${esc(m.name)} <span style="color:var(--faint);font-weight:400">· ${esc(m.desc)}</span></b>
      <small>${o ? `${o.running ? '<i class="dot" style="display:inline-block;margin-right:6px"></i>' : '<i class="dot off" style="display:inline-block;margin-right:6px"></i>'}${esc(o.title)} · ${esc({ video: 'live video', preview: 'preview', image: 'picture' }[o.kind] || '')}` : 'Nothing set'}</small></div></div>`);
    if (S.app.settings.screens === 'per') {
      const pk = h('<button class="btn btn-glass btn-sm"><span class="ic ic-grid"></span>Pick for this screen</button>');
      pk.onclick = () => { S.target = [m.name]; S.span = false; go('library', { filter: 'all' }); toast({ title: `Pick a wallpaper for ${m.name}`, sub: 'Press play on any wallpaper', ttl: 3500 }); };
      row.append(pk);
    }
    if (o) {
      if (!o.running && o.kind !== 'image') {
        const lg = h('<button class="btn btn-ghost btn-sm">Log</button>');
        lg.onclick = async () => toast({ title: `${m.name} log`, sub: (await prism.log(o.kind === 'lwe' ? 'scene' : m.name)).slice(-600) || '(empty)', err: true, ttl: 12000 });
        row.append(lg);
      }
      const st = h('<button class="btn btn-glass btn-sm"><span class="ic ic-stop"></span>Stop</button>');
      st.onclick = async () => { S.app = await prism.stop([m.name]); renderDisplays(); renderNow(); markLive(); };
      row.append(st);
    }
    v.append(row);
  }
  v.scrollTop = keepScroll;
}

// ── settings ─────────────────────────────────────────────────────────
const setS = async patch => { S.app = await prism.settings(patch); };
const optRow = (label, sub, control) => { const r = h(`<div class="row"><div class="l"><b>${label}</b><small>${sub}</small></div></div>`); r.append(control); return r; };
const swCtl = (key, invert = false) => {
  const on = invert ? !S.app.settings[key] : !!S.app.settings[key];
  const b = h(`<button class="switch ${on ? 'on' : ''}" role="switch" aria-checked="${on}"></button>`);
  b.onclick = () => { const val = b.classList.toggle('on'); b.setAttribute('aria-checked', val); setS({ [key]: invert ? !val : val }); };
  return b;
};
const segCtl = (key, opts, after) => {
  const r = h(`<div class="seg">${opts.map(([k, l]) => `<button data-k="${k}" class="${String(S.app.settings[key]) === String(k) ? 'on' : ''}">${l}</button>`).join('')}</div>`);
  $$('button', r).forEach(bt => bt.onclick = async () => { $$('button', r).forEach(x => x.classList.toggle('on', x === bt)); const k = bt.dataset.k; await setS({ [key]: /^\d+$/.test(k) ? +k : k }); after && after(); });
  return r;
};
const selCtl = (key, opts) => {
  const r = h(`<select>${opts.map(([k, l]) => `<option value="${esc(k)}" ${String(S.app.settings[key] ?? '') === String(k) ? 'selected' : ''}>${esc(l)}</option>`).join('')}</select>`);
  r.onchange = () => setS({ [key]: r.value });
  return r;
};
const sliderCtl = (key, min, max, step, unit = '') => {
  const r = h(`<div style="display:flex;align-items:center;gap:10px"><input type="range" min="${min}" max="${max}" step="${step}" value="${S.app.settings[key]}"><span class="v" style="min-width:42px;text-align:right"></span></div>`);
  const inp = $('input', r), val = $('.v', r);
  const paint = () => { val.textContent = inp.value + unit; inp.style.setProperty('--p', ((inp.value - min) / (max - min) * 100) + '%'); };
  paint(); inp.oninput = paint; inp.onchange = () => setS({ [key]: +inp.value });
  return r;
};

async function retheme() {
  const t = toast({ title: 'Redoing the colors', sub: 'Apps, borders, lock screen and terminal', bar: true, ttl: 0 });
  try { S.app = await prism.retheme(); dismiss(t); toast({ title: 'Colors redone', sub: 'Taken from the wallpaper on screen', ttl: 2500 }); }
  catch (e) { dismiss(t); toast({ title: 'Couldn\'t redo the colors', sub: cleanErr(e), err: true }); }
}

// Displays page: how wallpapers use your screens
function screensBox() {
  const box = h('<div class="box glass" style="margin:16px 0"><h3><span class="ic ic-screen"></span>Screens</h3><p>How a wallpaper uses your displays and fits on them.</p></div>');
  const multi = S.monitors.length >= 2;
  box.append(optRow('With more than one screen', multi ? 'Span and Stretch put one picture across all of them: Span keeps its shape (made for dual-screen wallpapers), Stretch squashes it to fit' : 'Plug in a second screen to span or pick one wallpaper per screen',
    segCtl('screens', [['same', 'Same on each'], ['per', 'One per screen'], ['span', 'Span'], ['stretch', 'Stretch across']], () => renderDisplays())));
  box.append(optRow('Fit', 'Fill covers the screen (crops edges), Fit shows all of it, Stretch ignores its shape, Tile repeats small pictures',
    segCtl('scaling', [['fill', 'Fill'], ['fit', 'Fit'], ['stretch', 'Stretch'], ['center', 'Center'], ['tile', 'Tile']])));
  if (multi) box.append(optRow('Sound plays on', 'With a video on each screen, only one plays sound', selCtl('soundOutput', [['', 'The first screen'], ...S.monitors.map(m => [m.name, `${m.name}${m.desc ? ' · ' + m.desc : ''}`])])));
  if (!multi) $$('.seg button', box)[0].parentElement.querySelectorAll('button:not([data-k=same])').forEach(b => { b.disabled = true; b.title = 'Needs two screens'; });
  return box;
}

function renderSettings() {
  const v = $('#view');
  const s = S.app.settings, b = S.app.bins;
  v.innerHTML = '';
  const head = h('<div class="head"><div><h1>Settings</h1><p>Changes apply to running wallpapers right away. Screen layout and fit are on the Displays page.</p></div><div class="spacer"></div></div>');
  const rt = h('<button class="btn btn-glass btn-sm"><span class="ic ic-refresh"></span>Redo colors</button>');
  rt.onclick = retheme;
  head.append(rt);
  v.append(head);
  const wrap = h('<div class="cards2"></div>');
  v.append(wrap);
  const box = (ic, title, sub) => { const x = h(`<div class="box glass"><h3><span class="ic ic-${ic}"></span>${title}</h3><p>${sub}</p></div>`); wrap.append(x); return x; };

  const sound = box('play', 'Sound', 'Live wallpapers with audio.');
  sound.append(optRow('Play wallpaper sound', 'Off by default: most people want a quiet desktop', swCtl('muted', true)));
  sound.append(optRow('Volume', '', sliderCtl('volume', 0, 100, 5, '%')));
  sound.append(optRow('Mute while a game is on screen', 'The wallpaper goes quiet, the game doesn\'t compete with it', swCtl('muteForGames')));
  sound.append(optRow('Mute while anything is fullscreen', 'Videos, streams and full-screen apps too', swCtl('muteForFullscreen')));

  const smart = box('gear', 'Smart pausing', 'Stop the live video (a still stays on screen) so the computer has its power back.');
  smart.append(optRow('Pause for games', 'Frees the graphics card while you play, starts again a few seconds after', swCtl('pauseOnFullscreen')));
  smart.append(optRow('Pause for anything fullscreen', 'Movies, browsers and apps in fullscreen too', swCtl('pauseAnyFullscreen')));
  smart.append(optRow('Pause on battery', 'Laptops: live wallpapers only while plugged in', swCtl('pauseOnBattery')));
  smart.append(h('<p style="color:var(--faint);font-size:12px;margin-top:6px">Covered by windows? It pauses by itself already.</p>'));

  const rot = box('refresh', 'Change by itself', 'Go through ~/Wallpapers one by one.');
  rot.append(optRow('Next wallpaper every', 'Uses the newest first and starts over at the end', segCtl('rotateMinutes', [[0, 'Never'], [15, '15 min'], [60, '1 hour'], [240, '4 hours'], [1440, 'Day']])));

  const col = box('spark', 'Colors', 'Torii\'s apps, window borders, lock screen, launcher and terminal.');
  col.append(optRow('Colors from the wallpaper', 'Each new wallpaper recolors the desktop to match', swCtl('autoTheme')));
  const rb = h('<button class="btn btn-glass btn-sm">Redo colors</button>'); rb.onclick = retheme;
  col.append(optRow('Colors look wrong?', 'Builds the theme again from what\'s on screen now', rb));

  const dl = box('down', 'Downloads', 'Wallpapers you get from Discover go to ~/Wallpapers.');
  dl.append(optRow('Quality', 'MotionBGs: 4K looks sharper on big screens, HD is a quarter of the size', segCtl('quality', [['hd', 'HD'], ['4k', '4K']])));
  const fo = h('<button class="btn btn-glass btn-sm"><span class="ic ic-folder"></span>Open folder</button>'); fo.onclick = () => prism.showFolder();
  dl.append(optRow('Your wallpapers', 'Drop pictures and videos in here; they show up in the Library', fo));

  const sys = box('screen', 'System', 'What Decorii uses under the hood.');
  const we = { installed: ['', 'installed'], missing: ['off', 'not installed'], nosteam: ['off', 'no Steam'] }[S.app.we] || ['off', '?'];
  const dep = (name, ok, txt) => `<div class="dep"><i class="dot ${ok ? '' : 'off'}"></i>${name}<code>${txt || (ok ? 'found' : 'missing')}</code></div>`;
  sys.append(h(`<div class="deps">${dep('mpvpaper (live videos)', b.mpv)}${dep('swaybg (pictures)', b.swaybg)}${dep('ffmpeg (stills + colors)', b.ffmpeg)}${dep('Wallpaper Engine (Workshop)', !we[0], we[1])}</div>`));
  sys.append(h('<p style="color:var(--dim);font-size:12.5px;margin-top:8px">Videos decode on the graphics card with a tiny buffer, so a live wallpaper costs little memory. Workshop scenes and web wallpapers show their preview picture.</p>'));
}

// ── toasts ───────────────────────────────────────────────────────────
function toast({ id, title, sub = '', thumb, err, ttl = 5000, bar, cancel }) {
  const t = h(`<div class="toast ${err ? 'err' : ''}" ${id ? `id="${esc(id)}"` : ''}>${thumb ? `<img src="${esc(thumb)}" alt="">` : ''}<div class="t"><b>${esc(title)}</b><small>${esc(sub)}</small>${bar ? '<div class="bar ind"><i></i></div>' : ''}</div></div>`);
  if (cancel) { const x = h('<button class="icon-btn" title="Cancel"><span class="ic ic-x"></span></button>'); x.onclick = () => { cancel(); dismiss(t); }; t.append(x); }
  else { t.onclick = () => dismiss(t); }
  $('#toasts').append(t);
  if (ttl) setTimeout(() => dismiss(t), ttl);
  return t;
}
function dismiss(t) { if (!t.isConnected) return; t.classList.add('out'); setTimeout(() => t.remove(), 350); }
