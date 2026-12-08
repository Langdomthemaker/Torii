// Mendii: the page. Backend channels: checks, check, fix, diagnose, errors, watch, setWatch, snapshots, goBack.
const { call, h, esc, toast, nav, icon } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });

const STATE = { ok: ['ok', 'Fine'], warn: ['warn', 'Needs a look'], bad: ['bad', 'Broken'], '': ['', 'Nothing to check'] };

// One check as a card: runs itself, shows the fix button and the exact commands.
function checkCard(c, preset) {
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
    again.onclick = () => { el.querySelector('.badge').textContent = 'Checking'; call('check', c.id).then(paint); };
    acts.prepend(again);
    el.querySelector('.said')?.remove();
    if (f.said) acts.after(h(`<pre class="out mono said">${esc(f.said)}</pre>`));
    return f;
  };
  el.done = (preset ? Promise.resolve(preset) : call('check', c.id)).then(paint).catch(e => paint({ state: 'bad', summary: String(e) }));
  return el;
}

async function health(v) {
  const sum = h('<div class="box summary"><div class="spinner"></div><div><div class="big">Checking everything</div><small style="color:var(--dim)">Internet, sound, disk, updates, services, Bluetooth</small></div></div>');
  v.append(h('<div class="head"><div><h1>Health</h1><p>Mendii checks the usual suspects and fixes them with one button. It always shows the commands, so next time you know them.</p></div></div>'), sum);
  const grid = h('<div class="grid" style="--min:300px"></div>');
  v.append(grid);
  const checks = await call('checks');
  const cards = checks.map(c => checkCard(c));
  cards.forEach(c => grid.append(c));
  const results = await Promise.all(cards.map(c => c.done));
  const bad = results.filter(f => f.state === 'bad' || f.state === 'warn');
  sum.innerHTML = '';
  sum.append(h(`<span class="dot ${bad.length ? (results.some(f => f.state === 'bad') ? 'bad' : 'warn') : 'ok'}" style="width:14px;height:14px"></span>`),
    h(`<div><div class="big">${bad.length ? `${bad.length} thing${bad.length === 1 ? '' : 's'} to look at` : 'All good'}</div><small style="color:var(--dim)">${bad.length ? 'Each card below has a fix button.' : 'Nothing needs fixing right now.'}</small></div>`));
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
    if (!text) return;
    out.innerHTML = '<div class="empty"><div class="spinner"></div></div>';
    const r = await call('diagnose', text);
    out.innerHTML = '';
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

nav({ health, ask, errors, back });
watchFoot().catch(() => {});
