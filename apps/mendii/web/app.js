// Mendii: the page. Backend channels: checks, check, fix, diagnose, errors, watch, setWatch, settings, setSettings, junk, clean, startup, skipUnit, tunii, snapshots, goBack.
const { call, h, esc, toast, nav, icon } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });

const STATE = { ok: ['ok', 'Fine'], warn: ['warn', 'Needs a look'], bad: ['bad', 'Broken'], '': ['', 'Nothing to check'] };

// One check as a card: runs itself, shows the fix button and the exact commands.
function checkCard(c, preset, onState) {
  const el = h(`<div class="box check"><div class="t"><span class="dot"></span><b>${esc(c.title)}</b><span class="grow"></span><span class="badge">Checking</span></div><div class="sum"></div><div class="acts"></div><details><summary>How Mendii checks</summary><pre class="out mono">${esc(c.how)}</pre></details></div>`);
  const paint = f => {
    const [cls, word] = STATE[f.state] || STATE[''];
    el.querySelector('.dot').className = `dot ${cls}`;
    const b = el.querySelector('.badge');
    b.className = `badge ${cls}`; b.textContent = word;
    el.querySelector('.sum').textContent = f.summary;
    const acts = el.querySelector('.acts');
    acts.innerHTML = '';
    if (f.fix) {
      const btn = h(`<button class="btn primary small">${esc(f.fix.label)}</button>`);
      btn.onclick = async () => {
        btn.disabled = true; btn.textContent = 'Fixing';
        try { const g = await call('fix', c.id); paint(g); toast(g.state === 'ok' ? `${c.title}: fixed` : `${c.title}: still not right`, g.summary, g.state !== 'ok'); }
        catch (e) { toast(`${c.title}: the fix didn't work`, String(e), true); paint(f); }
      };
      acts.append(btn, h(`<details><summary>What it runs</summary><pre class="out mono">${esc(f.fix.commands)}</pre></details>`));
    }
    const again = h(`<button class="btn small">${icon('refresh')}Check again</button>`);
    again.onclick = () => { el.querySelector('.badge').textContent = 'Checking'; call('check', c.id).then(paint).catch(e => paint({ state: 'bad', summary: String(e) })); };
    acts.prepend(again);
    el.querySelector('.said')?.remove();
    if (f.said) acts.after(h(`<pre class="out mono said">${esc(f.said)}</pre>`));
    if (onState) onState(c.id, f);
    return f;
  };
  el.done = (preset ? Promise.resolve(preset) : call('check', c.id)).then(paint).catch(e => paint({ state: 'bad', summary: String(e) }));
  return el;
}

async function health(v) {
  const sum = h('<div class="box summary"><div class="spinner"></div><div><div class="big">Checking everything</div><small style="color:var(--dim)">Internet, sound, disk, updates, graphics, memory and more</small></div></div>');
  v.append(h('<div class="head"><div><h1>Health</h1><p>Mendii checks the usual suspects and fixes them with one button. It always shows the commands, so next time you know them.</p></div></div>'), sum);
  const grid = h('<div class="grid" style="--min:300px"></div>');
  v.append(grid);
  const checks = await call('checks');
  const states = {};
  let ready = false;
  // the header follows the cards: every fix or re-check updates the count
  const summary = () => {
    const vals = Object.values(states);
    const bad = vals.filter(x => x === 'bad' || x === 'warn');
    sum.innerHTML = '';
    sum.append(h(`<span class="dot ${bad.length ? (vals.includes('bad') ? 'bad' : 'warn') : 'ok'}" style="width:14px;height:14px"></span>`),
      h(`<div><div class="big">${bad.length ? `${bad.length} thing${bad.length === 1 ? '' : 's'} to look at` : 'All good'}</div><small style="color:var(--dim)">${bad.length ? 'Each card below has a fix button.' : 'Nothing needs fixing right now.'}</small></div>`));
    // one button for every card's own fix, run one after another (each may ask for the password)
    const fixable = () => cards.map(c => c.querySelector('.acts .btn.primary')).filter(b => b && !b.disabled);
    if (fixable().length > 1) {
      const all = h(`<button class="btn primary">Fix all (${fixable().length})</button>`);
      all.onclick = async () => {
        all.disabled = true;
        for (const b of fixable()) { all.textContent = 'Fixing'; await b.onclick(); }
        all.textContent = 'Done';
      };
      sum.append(h('<span class="grow"></span>'), all);
    }
  };
  const cards = checks.map(c => checkCard(c, null, (id, f) => { states[id] = f.state; if (ready) summary(); }));
  cards.forEach(c => grid.append(c));
  await Promise.all(cards.map(c => c.done));
  ready = true;
  summary();
}

async function ask(v) {
  v.append(h('<div class="head"><div><h1>Something\'s wrong</h1><p>Say it in your own words, like "no sound in my headphones" or "games stutter". Mendii runs the right checks and tells you what to try.</p></div></div>'));
  const form = h(`<form class="ask"><input class="field" id="problem" placeholder="What's going on?" autocomplete="off"><button class="btn primary" type="submit">Find the problem</button></form>`);
  const out = h('<div></div>');
  v.append(form, out);
  form.querySelector('input').focus();
  form.onsubmit = async e => {
    e.preventDefault();
    const text = form.querySelector('input').value.trim();
    if (!text || form.dataset.busy) return;
    form.dataset.busy = '1';
    out.innerHTML = '<div class="empty"><div class="spinner"></div></div>';
    const r = await call('diagnose', text).catch(e => ({ error: String(e) })).finally(() => { delete form.dataset.busy; });
    out.innerHTML = '';
    if (!r || r.error) { out.append(h('<div class="tip">' + icon('info') + `<div>Mendii couldn't check that right now. ${esc((r && r.error) || '')}</div></div>`)); return; }
    if (!r.matched) {
      out.append(h('<div class="tip">' + icon('info') + '<div>Mendii didn\'t recognise that. Try naming the thing that\'s acting up (Wi-Fi, sound, Bluetooth, a game, the screen, an app), or run every check on the Health page.</div></div>'));
      return;
    }
    r.tips.forEach(t => out.append(h(`<div class="tip">${icon('info')}<div>${esc(t)}</div></div>`)));
    if (r.results.length) {
      out.append(h('<h2 class="sec">What Mendii checked</h2>'));
      const grid = h('<div class="grid" style="--min:300px"></div>');
      r.results.forEach(f => grid.append(checkCard(f, f)));
      out.append(grid);
    }
  };
}

async function errors(v) {
  v.append(h('<div class="head"><div><h1>Recent errors</h1><p>What complained since the computer started, grouped by program. A few are normal; the same one many times is worth a look.</p></div></div>'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const list = await call('errors');
  box.innerHTML = '';
  if (!list.length) { box.append(h('<div class="empty"><h3>No errors since the computer started</h3></div>')); return; }
  list.forEach(e => box.append(h(`<div class="row err"><span class="badge ${e.count > 5 ? 'bad' : 'warn'}">${e.count}</span><div class="l"><div class="who">${esc(e.who)}</div><div class="msg">${esc(e.last)}</div></div></div>`)));
}

const when = utc => {
  const d = new Date(String(utc).replace(' ', 'T') + 'Z');
  if (isNaN(d)) return utc;
  const today = new Date(), y = new Date(Date.now() - 864e5);
  const day = d.toDateString() === today.toDateString() ? 'Today' : d.toDateString() === y.toDateString() ? 'Yesterday' : d.toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' });
  return `${day}, ${d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' })}`;
};

async function back(v) {
  v.append(h('<div class="head"><div><h1>Go back in time</h1><p>Torii saves a copy of the system before every install and update. Going back restarts the computer as it was then. Your files in Home are never touched, and the system you have now is kept.</p></div></div>'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const list = await call('snapshots');
  box.innerHTML = '';
  if (!list.length) { box.append(h('<div class="empty"><h3>No copies yet</h3><p>Torii makes one the first time you install or update something.</p></div>')); return; }
  for (const s of list) {
    const r = h(`<div class="row"><div class="l"><b>${esc(s.headline)}</b><small>${esc(when(s.date))}${s.details.length ? ' · ' + esc(s.details.join(' · ')) : ''}</small></div></div>`);
    if (s.bootable) {
      const b = h('<button class="btn small">Go back to this</button>');
      b.onclick = async () => {
        if (b.dataset.sure !== '1') { b.dataset.sure = '1'; b.textContent = 'Restart and go back?'; b.classList.add('primary'); setTimeout(() => { b.dataset.sure = ''; b.textContent = 'Go back to this'; b.classList.remove('primary'); }, 4000); return; }
        b.disabled = true; b.textContent = 'Getting the copy ready';
        try { await call('goBack', s.n); } catch (e) { toast('Didn\'t go back', String(e), true); b.disabled = false; b.textContent = 'Go back to this'; }
      };
      r.append(b);
    } else r.append(h('<small style="color:var(--faint)">Can\'t start any more</small>'));
    box.append(r);
  }
}

// Footer: the watcher, with its last finding and an on/off switch
async function watchFoot() {
  const foot = document.getElementById('watch-foot');
  const w = await call('watch');
  const last = w.last;
  const note = !last ? 'Hasn\'t checked yet' : last.left.length ? `Found ${last.left.length} thing${last.left.length === 1 ? '' : 's'} while you were away` : 'All good last time';
  foot.innerHTML = '';
  const row = h(`<div class="row" style="padding:4px 0"><div class="l"><b style="font-size:12.5px">Check while I'm away</b><small style="font-size:11.5px">${esc(note)}</small></div><button class="switch ${w.on ? 'on' : ''}" aria-label="Check while I'm away"></button></div>`);
  row.querySelector('.switch').onclick = async e => {
    const btn = e.currentTarget;
    try { const on = await call('setWatch', !btn.classList.contains('on')); btn.classList.toggle('on', on); } catch (err) { toast('Couldn\'t change that', String(err), true); }
  };
  foot.append(row);
}

async function cleanup(v) {
  v.append(h('<div class="head"><div><h1>Clean up</h1><p>Junk the system piles up by itself. Each line says what it is; nothing goes until you press its button. Unused apps and packages are in Storii > Clean up.</p></div></div>'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const paint = list => {
    box.innerHTML = '';
    const total = list.reduce((n, j) => n + j.bytes, 0);
    box.append(h(`<div class="row"><div class="l"><b>${total > 1e9 ? (total / 1e9).toFixed(1) + ' GB' : Math.round(total / 1e6) + ' MB'} can go</b><small>Added up from everything below</small></div></div>`));
    for (const j of list) {
      const r = h(`<div class="row"><span class="dot ${j.bytes > 5e8 ? 'warn' : 'ok'}"></span><div class="l"><b>${esc(j.title)} <span style="color:var(--dim);font-weight:500">${esc(j.size)}</span></b><small>${esc(j.why)}</small></div></div>`);
      if (j.bytes > 0) {
        const b = h('<button class="btn small">Clean</button>');
        b.onclick = async () => {
          if (j.id === 'trash' && b.dataset.sure !== '1') { b.dataset.sure = '1'; b.textContent = 'Empty for good?'; b.classList.add('danger'); return; }
          b.disabled = true; b.innerHTML = '<span class="spinner" style="width:14px;height:14px"></span>';
          try { paint(await call('clean', j.id)); toast(`${j.title}: cleaned`); } catch (e) { toast('Not cleaned', String(e), true); b.disabled = false; b.textContent = 'Clean'; }
        };
        r.append(b);
      } else r.append(h('<small style="color:var(--faint)">Nothing here</small>'));
      box.append(r);
    }
  };
  paint(await call('junk'));
}

async function startup(v) {
  v.append(h('<div class="head"><div><h1>Startup</h1><p>How long the computer takes to start, what slows it down, and and what you can skip.</p></div></div>'));
  const top = h('<div class="box summary"><div class="spinner"></div><div class="big">Measuring</div></div>');
  const slow = h('<div class="box"></div>');
  const auto = h('<div class="box" style="margin-top:14px;display:flex;align-items:center;gap:14px"><div style="flex:1"><b>Apps that open when you log in</b><small style="display:block;color:var(--dim)">Chosen in Tunii. Fewer means a faster start.</small></div><button class="btn small">Open Tunii</button></div>');
  auto.querySelector('button').onclick = () => call('tunii').catch(() => {});
  v.append(top, h('<h2 class="sec">Slowest at startup</h2>'), slow, auto);
  const paint = st => {
    const m = st.total.match(/=\s*([\dmin. ]+s)/);
    top.innerHTML = '';
    top.append(h(`<span class="dot ok" style="width:14px;height:14px"></span>`), h(`<div><div class="big">${m ? `Starts in ${esc(m[1])}` : 'Startup time unknown'}</div><small style="color:var(--dim)">From power button to the desktop being ready</small></div>`));
    slow.innerHTML = '';
    st.slow.forEach(s => {
      const r = h(`<div class="row"><span class="badge ${s.secs > 5 ? 'warn' : ''}">${s.secs} s</span><div class="l"><b class="mono" style="font-size:13px">${esc(s.unit)}</b><small>${esc(s.skip || 'Part of starting the system')}</small></div></div>`);
      if (s.skip) {
        const b = h('<button class="btn small primary">Skip it</button>');
        b.onclick = async () => { try { paint(await call('skipUnit', s.unit)); toast('Skipped from now on'); } catch (e) { toast('Not changed', String(e), true); } };
        r.append(b);
      }
      slow.append(r);
    });
  };
  paint(await call('startup'));
}

async function settings(v) {
  v.append(h('<div class="head"><div><h1>Settings</h1><p>How Mendii looks after the computer while you\'re not watching.</p></div></div>'));
  let st = await call('settings');
  const w = await call('watch');
  const box = h('<div class="box"></div>');
  v.append(box);
  const row = (label, hint, ctl) => { const r = h(`<div class="row"><div class="l"><b>${esc(label)}</b><small>${esc(hint)}</small></div></div>`); r.append(ctl); box.append(r); };
  const sw = (on, fn) => { const b = h(`<button class="switch ${on ? 'on' : ''}" role="switch"></button>`); b.onclick = async () => { try { b.classList.toggle('on', await fn(!b.classList.contains('on'))); } catch (e) { toast('Not saved', String(e), true); } }; return b; };
  const save = async patch => { st = await call('setSettings', patch); return st; };
  row('Check while I\'m away', 'Runs every check in the background, quietly and at low priority', sw(w.on, on => call('setWatch', on)));
  const seg = h('<div class="seg"></div>');
  [['6h', 'Every 6 hours'], ['day', 'Daily'], ['week', 'Weekly']].forEach(([k, l]) => {
    const b = h(`<button class="${st.every === k ? 'on' : ''}">${l}</button>`);
    b.onclick = async () => { await save({ every: k }); seg.querySelectorAll('button').forEach(x => x.classList.toggle('on', x === b)); };
    seg.append(b);
  });
  row('How often', 'The first check runs 10 minutes after you log in', seg);
  row('Tell me what it finds', 'A notification when something needs you', sw(st.notify, async on => (await save({ notify: on })).notify));
  row('Fix small things by itself', 'Only fixes that need no password, like restarting a stuck sound service', sw(st.autofix, async on => (await save({ autofix: on })).autofix));
}

nav({ health, ask, errors, cleanup, startup, back, settings });
watchFoot().catch(() => {});
