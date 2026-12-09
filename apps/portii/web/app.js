// Portii: the page. Backend channels: state, dumps, add, progress, play, playing, stop, setUncap, remove, keys, importKeys,
// settings, setSettings, saves, backupSaves, openFolder.
const { call, h, esc, toast, nav, icon } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });
const fail = what => e => toast(what, String(e).replace(/^Error: /, ''), true);
const head = (title, sub) => h(`<div class="head"><div><h1>${title}</h1><p>${sub}</p></div></div>`);
const row = (label, hint, ctl) => { const r = h(`<div class="row"><div class="l"><b>${esc(label)}</b>${hint ? `<small>${esc(hint)}</small>` : ''}</div></div>`); if (ctl) r.append(ctl); return r; };
const sw = (on, fn) => { const b = h(`<button class="switch ${on ? 'on' : ''}" role="switch"></button>`); b.onclick = () => fn(b.classList.toggle('on')); return b; };
const COLORS = ['c0', 'c1', 'c2', 'c3'];

// a game being made ready shows on every page, and finishes by itself
let watching = null;
function watchBuild(after) {
  clearInterval(watching);
  const bar = document.getElementById('build') || h('<div id="build" class="build box"></div>');
  if (!bar.isConnected) document.querySelector('.view').prepend(bar);
  let moved = false;
  watching = setInterval(async () => {
    let p;
    try { p = await call('progress'); } catch { return; }   // a hiccup: ask again next tick
    if (!bar.isConnected) { moved = true; document.querySelector('.view').prepend(bar); }   // you changed page: the bar follows you
    if (!p) { clearInterval(watching); bar.remove(); return; }
    if (p.done) {
      clearInterval(watching); bar.remove();
      p.error ? toast(`${p.name} didn't get ready`, p.error, true) : toast(`${p.name} is ready`, 'Find it in your Library');
      if (after && !moved) after();   // only pull you to the Library if you stayed to watch
      return;
    }
    bar.innerHTML = `<div class="spinner"></div><div class="l"><b>Getting ${esc(p.name)} ready</b><small class="mono">${esc(p.line || 'Starting')}</small></div>`;
  }, 700);
}

// ---------- library ----------
async function library(v) {
  v.append(head('Library', 'Your Switch games, as PC games. Click Play; Super+F makes the window fullscreen.'));
  const st = await call('state');
  if (!st.sinch || st.missing.length) v.append(h(`<div class="notice"><div class="l"><b>Portii isn't fully installed</b><small>${st.missing.length ? 'Missing: ' + esc(st.missing.join(', ')) + '. ' : ''}Remove and add Portii again in Storii.</small></div></div>`));
  if (!st.games.length) {
    const e = h(`<div class="empty"><h3>No games yet</h3><p>Put a game you dumped from your own Switch in your games folder, then add it here. Portii turns it into a PC game once; after that it's one click.</p><button class="btn primary">${icon('down')}Add games</button></div>`);
    e.querySelector('button').onclick = () => document.querySelector('[data-page=add]').click();
    v.append(e);
    return;
  }
  const grid = h('<div class="grid games"></div>');
  st.games.forEach((g, i) => {
    const card = h(`<div class="box game"><div class="art ${COLORS[i % 4]}"><span>${esc(g.name.slice(0, 1))}</span></div><div class="info"><b>${esc(g.name)}</b><small>${g.built ? `Ready · ${esc(g.size)}` : 'Not finished yet'}</small></div><div class="acts"></div></div>`);
    const acts = card.querySelector('.acts');
    const play = h(`<button class="btn primary">${icon(g.built ? 'play' : 'down')}${g.playing ? 'Playing' : g.built ? 'Play' : 'Finish setup'}</button>`);
    play.disabled = g.playing;
    // an unfinished game: finishing it is adding it again, on the Add games page
    if (!g.built) play.onclick = () => document.querySelector('[data-page=add]').click();
    else play.onclick = async () => {
      try { await call('play', g.id); play.disabled = true; play.innerHTML = `${icon('play')}Playing`; watchPlay(play); } catch (e) { fail('Didn\'t start')(e); }
    };
    if (g.playing) watchPlay(play);
    const more = h('<details class="more"><summary>Options</summary></details>');
    more.append(row('Unlock frame rate', 'Runs past the game\'s own cap. If it then runs too fast, switch it off', sw(g.uncap, on => call('setUncap', { id: g.id, on }).catch(fail('Not saved')))));
    const rm = h('<button class="btn small">Remove</button>');
    rm.onclick = async () => {
      if (rm.dataset.sure !== '1') { rm.dataset.sure = '1'; rm.textContent = 'Sure? Saves are kept'; rm.classList.add('danger'); return; }
      try { await call('remove', g.id); card.remove(); toast(`Removed ${g.name}`, 'Its saves are kept'); } catch (e) { fail('Not removed')(e); }
    };
    more.append(row('Remove from Portii', 'Frees the space. Saves stay: add the game again and carry on', rm));
    acts.append(play);
    card.append(more);
    grid.append(card);
  });
  v.append(grid);
  v.append(h('<p class="fine">Portii sends encrypted crash logs (no game files) to improve the translator.</p>'));
  call('progress').then(p => p && !p.done && watchBuild(() => document.querySelector('[data-page=library]').click()));
}

function watchPlay(btn) {
  const t = setInterval(async () => {
    const p = await call('playing');
    if (p && p.running) return;
    clearInterval(t);
    btn.disabled = false; btn.innerHTML = `${icon('play')}Play`;
    if (p && !p.ok) toast('The game stopped with an error', p.error || '', true);
  }, 1500);
}

// ---------- add games ----------
async function add(v) {
  v.append(head('Add games', 'Portii looks in your games folder for dumps (NSP, NSZ, XCI, XCZ and homebrew NRO). A game\'s update in the same folder is added with it.'));
  const d = await call('dumps');
  const bar = h(`<div class="box folder"><div class="l"><b class="mono">${esc(d.folder)}</b><small>Your games folder. Change it in Settings.</small></div></div>`);
  const open = h(`<button class="btn small">${icon('folder')}Open it</button>`);
  open.onclick = () => call('openFolder', 'games');
  const again = h(`<button class="btn small">${icon('refresh')}Look again</button>`);
  again.onclick = () => document.querySelector('[data-page=add]').click();
  bar.append(open, again);
  v.append(bar);
  const box = h('<div class="box"></div>');
  v.append(box);
  if (!d.dumps.length) { box.append(h('<div class="empty"><h3>No dumps in the folder yet</h3><p>Copy the game files you dumped from your own console here, then press Look again.</p></div>')); }
  for (const x of d.dumps) {
    const r = row(x.name, x.orphan ? 'An update without its game: put the game in the folder too' : `${x.homebrew ? 'Homebrew' : 'Game'} · ${x.size}${x.update ? ' · with its update' : ''}`);
    r.prepend(h(`<span class="dot ${x.added ? 'ok' : ''}"></span>`));
    if (!x.orphan) {
      const b = h(`<button class="btn small ${x.added ? '' : 'primary'}">${x.added ? 'Add again' : 'Add'}</button>`);
      b.onclick = async () => {
        try { await call('add', { file: x.file, update: x.update }); toast(`Getting ${x.name} ready`, 'The first time takes a few minutes. You can keep using the computer'); watchBuild(() => document.querySelector('[data-page=library]').click()); }
        catch (e) { fail('Not added')(e); if (String(e).includes('keys')) document.querySelector('[data-page=keys]').click(); }
      };
      r.append(b);
    }
    box.append(r);
  }
  call('progress').then(p => p && !p.done && watchBuild());
}

// ---------- keys ----------
async function keys(v) {
  v.append(head('Keys', 'Switch games are locked with keys that only your own console has. Portii needs a copy of them to open games you dumped. Homebrew needs no keys.'));
  const paint = k => {
    k = k || {};
    box.innerHTML = '';
    box.append(row('prod.keys', k.prod ? 'Copied into Portii' : 'Needed for games', h(`<span class="badge ${k.prod ? 'ok' : 'warn'}">${k.prod ? 'Ready' : 'Missing'}</span>`)));
    box.append(row('title.keys', k.title ? 'Copied into Portii' : 'Optional: some games need it', h(`<span class="badge ${k.title ? 'ok' : ''}">${k.title ? 'Ready' : 'Not there'}</span>`)));
    const imp = h(`<button class="btn small primary">Copy them in</button>`);
    imp.disabled = !k.found;
    imp.onclick = () => call('importKeys').then(k2 => { paint(k2); toast('Keys copied', 'Only Portii can read them'); }, fail('Not copied'));
    box.append(row(k.found ? `Found in ${k.found}` : 'Not found yet', 'Put prod.keys (and title.keys) in ~/.switch or your games folder', imp));
  };
  const box = h('<div class="box"></div>');
  v.append(box);
  const open = h(`<button class="btn small">${icon('folder')}Open ~/.switch</button>`);
  open.onclick = () => call('openFolder', 'keys');
  v.append(h('<div class="tip" style="margin-top:14px">' + icon('info') + '<div>Get them from your own Switch with a key dumping tool (search "Lockpick RCM guide"). Portii keeps its copy in a private folder only your account can read, and never sends them anywhere.</div></div>'));
  v.append(open);
  paint(await call('keys'));
}

// ---------- play on switch ----------
async function switchPage(v) {
  v.append(head('Play on your Switch', 'Your PC runs the game at full speed and sends the picture to your Switch over Wi-Fi. The Switch is the screen and the controller; the PC does the hard work, so games run smoother than they do on the console.'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const busy = (b, p) => { const was = b.innerHTML; b.disabled = true; b.innerHTML = '<span class="spinner" style="width:14px;height:14px;border-width:2px"></span>' + b.textContent; return p.finally(() => { b.disabled = false; b.innerHTML = was; }); };
  const paint = s => {
    s = s || {};
    box.innerHTML = '';
    const step = (n, done, t, d, ctl) => {
      const r = row(`${n}. ${t}`, d, ctl || h(`<span class="badge ${done ? 'ok' : ''}">${done ? 'Done' : 'To do'}</span>`));
      if (done) r.classList.add('done');
      box.append(r);
    };
    const get = h(`<button class="btn small primary">${icon('down')}Get Sunshine</button>`);
    get.onclick = () => busy(get, call('streamInstall')).then(s2 => { paint(s2); toast('Sunshine installed', 'It sends the picture to your Switch'); }, fail('Not installed'));
    step(1, s.installed, 'Get Sunshine on this PC', 'The free streaming program Portii uses. It comes from Flathub, like apps in Storii', s.installed ? null : get);
    const ports = h(`<button class="btn small primary">${icon('lock')}Allow it</button>`);
    ports.onclick = () => busy(ports, call('streamPorts')).then(s2 => { paint(s2); toast('Allowed', 'Only devices on your home network can connect'); }, fail('Not changed'));
    step(2, s.ports || !s.ufw, 'Let your Switch reach the PC', 'Opens Sunshine\'s ports in the firewall for your home network only, never the internet', s.ports || !s.ufw ? null : ports);
    step(3, false, 'Put Moonlight on your Switch', 'On a Switch running homebrew: copy Moonlight-Switch (moonlight.nro, from its GitHub releases) to /switch on the SD card, then open it from the Homebrew Menu',
      h('<span class="badge">On the Switch</span>'));
    const go = h(`<button class="btn small primary">${icon('play')}${s.running ? 'Update game list' : 'Start'}</button>`);
    go.disabled = !s.installed;
    go.onclick = () => busy(go, call('streamStart')).then(r => { toast(`${r.games} game${r.games === 1 ? '' : 's'} ready on the Switch`, 'Pick one in Moonlight'); setTimeout(() => call('streamState').then(paint), 3000); }, fail('Could not start'));
    step(4, s.running, 'Start streaming', 'Each finished game in your Library shows up by name in Moonlight. Picking one starts it here', go);
    const pair = h(`<button class="btn small">${icon('lock')}Enter the PIN</button>`);
    pair.disabled = !s.running;
    pair.onclick = () => call('streamPair');
    step(5, false, 'Pair once', 'The first time, Moonlight shows a 4-digit PIN. Type it on the page this opens (Sunshine asks you to make a login the very first time)', pair);
    if (s.addresses.length) box.append(row('This PC\'s address', 'Moonlight usually finds the PC by itself. If not, add it by hand with this address', h(`<span class="mono">${s.addresses.map(esc).join(', ')}</span>`)));
  };
  paint(await call('streamState'));
  v.append(h('<div class="tip" style="margin-top:14px">' + icon('info') + '<div>For the smoothest picture, put the PC on a cable and the Switch near the router (5 GHz Wi-Fi). Moonlight\'s settings on the Switch: 720p, 60 FPS, around 15 Mbps is a good start. Games run in handheld mode while streaming, which looks right on the Switch screen and leaves the PC more power for frames.</div></div>'));
}

// ---------- saves ----------
async function saves(v) {
  v.append(head('Saves', 'Each game keeps its saves in its own folder. Removing a game keeps them.'));
  const top = h('<div style="display:flex;gap:8px;margin-bottom:14px"></div>');
  const bk = h(`<button class="btn primary">${icon('copy')}Back up all saves</button>`);
  bk.onclick = () => call('backupSaves').then(n => toast(`Saved to ~/${n}`, 'Keep a copy somewhere safe'), fail('No backup made'));
  const open = h(`<button class="btn">${icon('folder')}Open the saves folder</button>`);
  open.onclick = () => call('openFolder', 'saves');
  top.append(bk, open);
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(top, box);
  const list = await call('saves');
  box.innerHTML = '';
  if (!list.length) box.append(h('<div class="empty"><p>No saves yet. They appear after you play.</p></div>'));
  list.forEach(s => box.append(row(s.name, s.size)));
}

// ---------- settings ----------
async function settings(v) {
  v.append(head('Settings', 'How Portii finds and runs games.'));
  let st = await call('settings');
  const save = p => call('setSettings', p).then(x => { st = x; toast('Saved'); return x; }, fail('Not saved'));
  const box = h('<div class="box"></div>');
  const f = h(`<form class="inline"><input class="field mono" value="${esc(st.folder)}" spellcheck="false"><button class="btn small" type="submit">Use it</button></form>`);
  f.onsubmit = e => { e.preventDefault(); save({ folder: f.querySelector('input').value }); };
  box.append(row('Games folder', 'Where your dumps are. Made for you if it doesn\'t exist', f));
  box.append(row('TV mode', 'Games think the console is docked and pick their sharper 1080p look. Off: handheld 720p, lighter on slow PCs', sw(st.docked, on => save({ docked: on }))));
  box.append(row('Unlock frame rate for new games', 'You can still change it per game in the Library', sw(st.uncapNew, on => save({ uncapNew: on }))));
  box.append(row('Send crash reports', 'Helps make more games work. Turning this off is not recommended.', sw(st.reports, on => save({ reports: on }))));
  v.append(box);
}

// ---------- help ----------
function help(v) {
  v.append(head('How it works', 'Portii is a beta. Here\'s what it does and what to expect.'));
  const steps = [
    ['Dump your own games', 'Portii plays games you own, copied from your own Switch. It doesn\'t download games, and it can\'t open ones that aren\'t yours to dump.'],
    ['Portii makes a PC version once', 'Sinch reads the game\'s code and rewrites it as a PC program. That takes a few minutes the first time; then Play starts it straight away.'],
    ['Many games don\'t work yet', 'Sinch is young. Some games run, some start and stop, some don\'t start. The error says where it stopped, and Sinch gets better with Torii updates.'],
    ['Controllers', 'Plug in or pair a controller before you press Play. Keyboard works too.'],
    ['Saves are safe', 'Removing or remaking a game never touches its saves. Back them up from the Saves page.'],
  ];
  const box = h('<div class="box steps"></div>');
  steps.forEach(([t, b], i) => box.append(h(`<div class="step"><div class="n">${i + 1}</div><div class="l"><b>${esc(t)}</b><p>${esc(b)}</p></div></div>`)));
  v.append(box);
}

nav({ library, add, keys, switch: switchPage, saves, settings, help });
