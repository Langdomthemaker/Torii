// Gamii: the page. Backend channels: setup, games, tweakInfo, compose, applyTweak, tasks, end, tweaks, applySystemTweak, steam.
const { call, h, esc, toast, nav, icon, fmt } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });

let library = null;
const loadGames = async () => (library = library || await call('games'));
const artHtml = g => g.art ? '' : esc(g.name);
const gameCard = (g, onClick) => {
  const c = h(`<button class="game"><div class="art">${artHtml(g)}</div><div class="meta"><b>${esc(g.name)}</b><small>${esc(g.size)} · ${esc(g.proton)}</small></div></button>`);
  if (g.art) c.querySelector('.art').style.backgroundImage = `url("${g.art}")`;
  c.onclick = () => onClick(g);
  return c;
};
const noSteam = v => v.append(h('<div class="empty"><h3>Steam isn\'t set up yet</h3><p>Install Steam from Storii and log in once; your games show up here.</p></div>'));

async function games(v) {
  v.append(h('<div class="head"><div><h1>Games</h1><p>Your Steam games and the Proton each one uses. Pick one to tweak it.</p></div></div>'));
  const lib = await loadGames();
  if (!lib.steam) return noSteam(v);
  if (!lib.games.length) { v.append(h('<div class="empty"><h3>No games installed yet</h3></div>')); return; }
  const grid = h('<div class="grid games"></div>');
  lib.games.forEach(g => grid.append(gameCard(g, x => tweak(document.querySelector('.view'), x))));
  v.append(grid);
  const logs = lib.games.filter(g => g.log && g.log.length);
  if (logs.length) {
    v.append(h('<h2 class="sec">Why a game didn\'t start<small>from its Proton log</small></h2>'));
    logs.forEach(g => v.append(h(`<div class="box" style="margin-bottom:10px"><h3>${esc(g.name)}</h3><pre class="out mono">${esc(g.log.join('\n'))}</pre></div>`)));
  }
}

async function tweak(v, game) {
  document.querySelectorAll('.nav[data-page]').forEach(b => b.classList.toggle('on', b.dataset.page === 'tweak'));
  v.innerHTML = '';
  v.append(h('<div class="head"><div><h1>Tweak a game</h1><p>Gamii picks the launch options that suit this computer. You can change any of them before applying.</p></div></div>'));
  const lib = await loadGames();
  if (!lib.steam) return noSteam(v);
  if (!game) {
    const grid = h('<div class="grid games picker"></div>');
    lib.games.forEach(g => grid.append(gameCard(g, x => tweak(v, x))));
    v.append(h('<h2 class="sec">Pick a game</h2>'), grid);
    return;
  }
  const info = await call('tweakInfo', game.appid);
  const head = h(`<div class="picked">${game.art ? `<img src="${esc(game.art)}" alt="">` : ''}<div><h2 style="font-size:20px">${esc(game.name)}</h2><small style="color:var(--dim)">${esc(game.proton)}</small><div style="margin-top:8px"><button class="btn small">Pick another</button></div></div></div>`);
  head.querySelector('button').onclick = () => tweak(v);
  const box = h('<div class="box"></div>');
  const picked = new Set(info.options.filter(o => o.on).map(o => o.id));
  for (const o of info.options) {
    const r = h(`<div class="opt"><div class="l" style="flex:1"><b>${esc(o.label)}</b><small style="display:block;color:var(--dim)">${esc(o.why)}</small></div><button class="switch ${o.on ? 'on' : ''}" aria-label="${esc(o.label)}"></button></div>`);
    r.querySelector('.switch').onclick = e => { const on = e.currentTarget.classList.toggle('on'); on ? picked.add(o.id) : picked.delete(o.id); paint(); };
    box.append(r);
  }
  const extra = h(`<div class="opt"><div class="l" style="flex:1"><b>Your own options</b><small style="display:block;color:var(--dim)">Anything else you had, kept as it is</small></div><input class="field" style="width:280px" value="${esc(info.extra)}" placeholder="e.g. -novid"></div>`);
  extra.querySelector('input').oninput = () => paint();
  box.append(extra);
  const line = h('<div class="line"></div>');
  const acts = h('<div style="display:flex;gap:8px;margin-top:12px;align-items:center"></div>');
  const apply = h(`<button class="btn primary">${icon('check')}Apply to Steam</button>`);
  const copy = h('<button class="btn">Copy</button>');
  const note = h(`<small style="color:var(--faint)">${info.steamRunning ? 'Steam is open: close it (Steam > Exit) to apply, or copy this into the game\'s Properties > Launch options.' : 'Steam is closed, so Gamii can write it in (a backup is kept).'}</small>`);
  acts.append(apply, copy, note);
  let current = '';
  async function paint() { current = await call('compose', { picked: [...picked], extra: extra.querySelector('input').value }); line.textContent = current; }
  apply.onclick = async () => {
    apply.disabled = true;
    try { await call('applyTweak', { appid: game.appid, line: current }); toast(`${game.name} is tweaked`, 'Start it from Steam as usual'); }
    catch (e) { toast('Not applied', String(e), true); }
    apply.disabled = false;
  };
  copy.onclick = () => navigator.clipboard.writeText(current).then(() => toast('Copied', 'Steam: right-click the game > Properties > Launch options'));
  await paint();
  v.append(head, box, h('<h2 class="sec">Launch options</h2>'), line, acts);
  if (info.current) v.append(h(`<p style="color:var(--faint);margin-top:10px;font-size:12.5px">Before: <code>${esc(info.current)}</code></p>`));
}

async function tasks(v) {
  v.append(h('<div class="head"><div><h1>Task manager</h1><p>What\'s using the computer right now. End something to free it up; parts that keep the desktop running can\'t be ended here.</p></div></div>'));
  const meters = h('<div class="grid meters"></div>');
  const table = h('<div class="box"><table class="tasks"><thead><tr><th>App</th><th>CPU</th><th>Memory</th><th></th></tr></thead><tbody></tbody></table></div>');
  v.append(meters, table);
  const meter = (title, big, pct, sub) => `<div class="box meter"><small>${title}</small><b>${big}</b><div class="bar"><i style="width:${Math.min(100, Math.max(0, pct))}%"></i></div><small>${sub || ''}</small></div>`;
  const tick = async () => {
    if (!table.isConnected) return;
    const t = await call('tasks');
    const g = t.gpu;
    meters.innerHTML = meter('CPU', fmt.pct(t.cpu), t.cpu, t.cpuTemp ? `${Math.round(t.cpuTemp)} °C` : '')
      + meter('Memory', fmt.bytes(t.memUsed), t.memUsed / t.memTotal * 100, `of ${fmt.bytes(t.memTotal)}${t.swapUsed ? ` · ${fmt.bytes(t.swapUsed)} compressed` : ''}`)
      + (g ? meter('Graphics', fmt.pct(g.busy), g.busy, [g.vramUsed ? `${fmt.bytes(g.vramUsed)} of ${fmt.bytes(g.vramTotal)} video memory` : '', g.temp ? `${g.temp} °C` : ''].filter(Boolean).join(' · ')) : '');
    const body = table.querySelector('tbody');
    body.innerHTML = '';
    for (const a of t.apps) {
      const r = h(`<tr><td>${esc(a.name)}</td><td class="n">${a.cpu.toFixed(1)}%</td><td class="n">${fmt.bytes(a.mem)}</td><td style="width:90px;text-align:right"></td></tr>`);
      if (!a.keep) {
        const b = h('<button class="btn small">End</button>');
        b.onclick = async () => {
          if (b.dataset.sure !== '1') { b.dataset.sure = '1'; b.textContent = 'Sure?'; b.classList.add('danger'); return; }
          try { await call('end', a); toast(`Ended ${a.name}`); } catch (e) { toast('Couldn\'t end it', String(e), true); }
        };
        r.lastElementChild.append(b);
      }
      body.append(r);
    }
  };
  await tick();
  const timer = setInterval(() => { if (!table.isConnected) clearInterval(timer); else if (!document.hidden) tick(); }, 2000);
}

async function tweaks(v) {
  v.append(h('<div class="head"><div><h1>Suggested tweaks</h1><p>System settings that help games. Each says why; nothing changes until you press its button.</p></div></div>'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const paint = list => {
    box.innerHTML = '';
    for (const t of list) {
      const r = h(`<div class="row"><span class="dot ${t.ok ? 'ok' : 'warn'}"></span><div class="l"><b>${esc(t.title)}</b><small>${esc(t.summary)}</small></div></div>`);
      if (t.fix) {
        const b = h(`<button class="btn small primary">${esc(t.fix)}</button>`);
        b.onclick = async () => { b.disabled = true; try { paint(await call('applySystemTweak', t.id)); toast('Done', t.title); } catch (e) { toast('Not changed', String(e), true); b.disabled = false; } };
        r.append(b);
      }
      box.append(r);
    }
    const t = h(`<div class="row"><span class="dot"></span><div class="l"><b>Background apps</b><small>The Task manager shows what's using memory and CPU while you play.</small></div><button class="btn small">Open it</button></div>`);
    t.querySelector('button').onclick = () => document.querySelector('.nav[data-page="tasks"]').click();
    box.append(t);
  };
  paint(await call('tweaks'));
}

async function setup(v) {
  v.append(h('<div class="head"><div><h1>Setup check</h1><p>The pieces games need, checked in a second.</p></div></div>'));
  const box = h('<div class="box"></div>');
  (await call('setup')).forEach(c => box.append(h(`<div class="row"><span class="dot ${c.state}"></span><div class="l"><b>${esc(c.title)}</b><small>${esc(c.summary)}</small></div></div>`)));
  v.append(box);
}

// ---------- FPS overlay (MangoHud) ----------
async function overlay(v) {
  v.append(h('<div class="head"><div><h1>FPS overlay</h1><p>What the in-game overlay shows. Turn it on per game under Tweak a game; press the toggle key in a game to hide it.</p></div></div>'));
  let st = await call('hud');
  if (!st.installed) v.append(h('<div class="tip">' + icon('info') + '<div>MangoHud isn\'t installed yet. Get it from Storii (search "MangoHud"); these settings are kept for when it is.</div></div>'));
  const set = async patch => { try { st = await call('setHud', patch); paintPreview(); } catch (e) { toast('Not saved', String(e), true); } };
  const row = (label, hint, ctl) => { const r = h(`<div class="opt"><div class="l" style="flex:1"><b>${esc(label)}</b>${hint ? `<small style="display:block;color:var(--dim)">${esc(hint)}</small>` : ''}</div></div>`); r.append(ctl); return r; };
  const sw = key => { const b = h(`<button class="switch ${st.settings[key] ? 'on' : ''}" role="switch"></button>`); b.onclick = () => set({ [key]: b.classList.toggle('on') }); return b; };
  const seg = (key, opts) => { const g = h('<div class="seg"></div>'); opts.forEach(([k, l]) => { const b = h(`<button class="${String(st.settings[key]) === String(k) ? 'on' : ''}">${esc(l)}</button>`); b.onclick = () => { g.querySelectorAll('button').forEach(x => x.classList.toggle('on', x === b)); set({ [key]: k }); }; g.append(b); }); return g; };
  const wrap = h('<div class="hud-wrap"></div>');
  const left = h('<div></div>'), prev = h('<div class="hud-prev box"><div class="hud"></div><small>Preview</small></div>');
  wrap.append(left, prev);
  v.append(wrap);
  const show = h('<div class="box"><h3>Show</h3></div>');
  [['fps', 'Frames per second', ''], ['frametime', 'Frame time graph', 'Spikes here are the stutters you feel'], ['cpu_stats', 'CPU load', ''], ['cpu_temp', 'CPU temperature', ''],
   ['gpu_stats', 'Graphics card load', ''], ['gpu_temp', 'Graphics card temperature', ''], ['ram', 'Memory used', ''], ['vram', 'Video memory used', 'Running out causes stutter']].forEach(([k, l, hint]) => show.append(row(l, hint, sw(k))));
  const look = h('<div class="box" style="margin-top:14px"><h3>Look</h3></div>');
  look.append(row('Corner', '', seg('position', [['top-left', 'Top left'], ['top-right', 'Top right'], ['bottom-left', 'Bottom left'], ['bottom-right', 'Bottom right']])));
  look.append(row('Layout', 'One line across the top takes less room', seg('horizontal', [[false, 'List'], [true, 'One line']])));
  look.append(row('Text size', '', seg('font_size', [[16, 'Small'], [20, 'Medium'], [26, 'Large']])));
  look.append(row('Background', '', seg('background_alpha', [['0', 'None'], ['0.4', 'Light'], ['0.8', 'Dark']])));
  const play = h('<div class="box" style="margin-top:14px"><h3>Playing</h3></div>');
  play.append(row('FPS limit', 'A steady cap feels smoother than jumping numbers, and keeps the card cooler', seg('fps_limit', [[0, 'Off'], [30, '30'], [60, '60'], [120, '120'], [144, '144'], [165, '165']])));
  play.append(row('Hide/show key', 'Press it in a game', seg('toggle_hud', [['Shift_R+F12', 'Right Shift + F12'], ['F12', 'F12'], ['Shift_L+F1', 'Left Shift + F1']])));
  left.append(show, look, play);
  function paintPreview() {
    const s = st.settings, lines = [];
    if (s.fps) lines.push('<b>144</b> FPS');
    if (s.frametime) lines.push('<i class="ft"></i>');
    if (s.cpu_stats) lines.push(`CPU 23%${s.cpu_temp ? ' · 61°' : ''}`);
    if (s.gpu_stats) lines.push(`GPU 71%${s.gpu_temp ? ' · 66°' : ''}`);
    if (s.ram) lines.push('RAM 9.8 GB');
    if (s.vram) lines.push('VRAM 5.1 GB');
    const hud = prev.querySelector('.hud');
    hud.className = `hud ${s.position} ${s.horizontal ? 'row' : ''}`;
    hud.style.fontSize = `${s.font_size * 0.6}px`;
    hud.style.background = `rgba(0,0,0,${s.background_alpha})`;
    hud.innerHTML = lines.map(l => `<span>${l}</span>`).join('') || '<span>Nothing picked</span>';
  }
  paintPreview();
}

// ---------- Proton versions ----------
async function proton(v) {
  v.append(h('<div class="head"><div><h1>Proton versions</h1><p>Proton runs Windows games. Steam brings its own; GE-Proton is a community build that fixes extra games and adds FSR. Restart Steam after adding one, then pick it in a game\'s Properties > Compatibility.</p></div></div>'));
  const top = h('<div class="box" style="display:flex;align-items:center;gap:14px;margin-bottom:14px"><div style="flex:1"><b>GE-Proton</b><small style="display:block;color:var(--dim)" id="ge-note">Checking for the newest version</small></div></div>');
  const add = h(`<button class="btn primary">${icon('down')}Add the newest</button>`);
  top.append(add);
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(top, box);
  const paint = list => {
    box.innerHTML = '';
    if (!list.length) { box.append(h('<div class="empty"><h3>No Proton yet</h3><p>Steam downloads one the first time you start a Windows game.</p></div>')); return; }
    for (const p of list) {
      const r = h(`<div class="row"><span class="dot ${p.custom ? 'ok' : ''}"></span><div class="l"><b>${esc(p.name)}</b><small>${p.custom ? `Added by you · ${p.games ? `${p.games} game${p.games === 1 ? '' : 's'} use it` : 'no game uses it'}` : 'From Steam'}</small></div></div>`);
      if (p.custom) {
        const rm = h('<button class="btn small">Remove</button>');
        rm.onclick = async () => {
          if (rm.dataset.sure !== '1') { rm.dataset.sure = '1'; rm.textContent = p.games ? 'Games use it. Sure?' : 'Sure?'; rm.classList.add('danger'); return; }
          try { paint(await call('protonRemove', p.name)); toast(`Removed ${p.name}`); } catch (e) { toast('Not removed', String(e), true); }
        };
        r.append(rm);
      }
      box.append(r);
    }
  };
  const note = t => { const n = document.getElementById('ge-note'); if (n) n.textContent = t; };   // the page may be gone by then
  call('geLatest').then(t => note(`Newest: ${t}. Downloaded from GitHub and checked against its checksum.`), () => note('Couldn\'t reach GitHub right now.'));
  add.onclick = async () => {
    add.disabled = true; add.innerHTML = '<span class="spinner" style="width:16px;height:16px"></span>Downloading (about 500 MB)';
    try { const r = await call('geInstall'); paint(r.list); toast(`${r.installed} is ready`, 'Restart Steam to see it'); }
    catch (e) { toast('GE-Proton wasn\'t added', String(e), true); }
    add.disabled = false; add.innerHTML = `${icon('down')}Add the newest`;
  };
  paint(await call('protons'));
}

nav({ games, tweak: v => tweak(v), tasks, tweaks, overlay, proton, setup });
