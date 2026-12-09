// Termii: the page. Backend channels: commands, rank, try, apps, launch, drivers, setupDrivers, backup, restore, backups, editConfig, terminal, lessons, lessonStart, lessonRun.
const { call, h, esc, toast, nav, icon } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });

const CAT_ICON = { 'Look around': 'eye', Files: 'folder', Search: 'search', 'Power moves': 'bolt', Network: 'wifi', Software: 'box', Torii: 'gear', 'Your computer': 'cpu', Gaming: 'pad' };
let commands = [];

function paintRank(r) {
  document.getElementById('rank').innerHTML = `<div class="rank"><b>${esc(r.name)}</b><div class="bar"><i style="width:${Math.min(100, r.tried / Math.max(1, r.total) * 100)}%"></i></div><small>${r.tried} of ${r.total} commands tried</small></div>`;
}

// one command: what it does, a picture in words, copy, and a safe example to run right here
function card(c) {
  const el = h(`<div class="box cmd"><div class="t"><code class="big">${esc(c.cmd)}</code><span class="badge">${esc(c.level)}</span>${c.tried ? `<span class="badge ok">${icon('check')}Tried</span>` : ''}</div>
    <div class="what">${esc(c.what)}</div><div class="pic">${esc(c.pic)}</div><div class="acts"></div></div>`);
  const acts = el.querySelector('.acts');
  const run = h(`<button class="btn small primary" title="Runs a safe example: ${esc(c.example)}">${icon('play')}Try it</button>`);
  const copy = h(`<button class="btn small">${icon('copy')}Copy</button>`);
  acts.append(run, copy);
  copy.onclick = () => navigator.clipboard.writeText(c.cmd).then(() => toast('Copied', 'Paste it in the terminal with Ctrl+Shift+V'));
  run.onclick = async () => {
    run.disabled = true;
    el.querySelector('pre')?.remove();
    try {
      const r = await call('try', c.cmd);
      el.append(h(`<pre class="out mono">$ ${esc(r.ran)}\n${esc(r.out || '(done, no output)')}</pre>`));
      toast(r.note, '', !r.ok);
      paintRank(r.rank);
      if (r.ok && !c.tried) { c.tried = true; el.querySelector('.t').append(h(`<span class="badge ok">${icon('check')}Tried</span>`)); }
    } catch (e) { toast('Didn\'t run', String(e), true); }
    run.disabled = false;
  };
  return el;
}

function list(v, title, sub, items) {
  v.append(h(`<div class="head"><div><h1>${esc(title)}</h1><p>${esc(sub)}</p></div></div>`));
  if (!items.length) { v.append(h('<div class="empty"><h3>Nothing matches</h3><p>Try one word, like "copy" or "space".</p></div>')); return; }
  const grid = h('<div class="grid cmds"></div>');
  items.forEach(c => grid.append(card(c)));
  v.append(grid);
}

async function home(v) {
  const d = await call('drivers').catch(() => null);
  if (d) {
    const n = h(`<div class="notice"><div class="l"><b>${esc(d.text)}</b>${d.more ? `<small>${esc(d.more)}</small>` : ''}</div><button class="btn small primary">Set up</button></div>`);
    n.querySelector('button').onclick = () => call('setupDrivers');
    v.append(n);
  }
  v.append(h('<div class="head"><div><h1>Your Torii apps</h1><p>Each one does one job. Open any of them from here, or tap Super and type its name.</p></div></div>'));
  const grid = h('<div class="grid apps"></div>');
  for (const a of await call('apps')) {
    const b = h(`<button class="app"><img src="${esc(a.icon)}" alt=""><div><b>${esc(a.name)}</b><small>${esc(a.what)}</small></div></button>`);
    b.onclick = () => call('launch', a.id);
    grid.append(b);
  }
  v.append(grid);
  const t = h(`<div class="box" style="margin-top:16px;display:flex;align-items:center;gap:14px"><div style="flex:1"><b>Learn the terminal</b><small style="display:block;color:var(--dim)">Pick a topic on the left. Every command has a safe example you can run right here, and you rank up as you go.</small></div><button class="btn small">${icon('term')}Open a terminal</button></div>`);
  t.querySelector('button').onclick = () => call('terminal');
  v.append(t);
}

const STEPS = [
  ['Save a backup of your look', 'Copies your desktop config (hypr, rofi, waybar, quickshell) to a dated folder in your home. Do this before big experiments.', 'Back up now', async () => { const n = await call('backup'); toast(`Saved to ~/${n}`, 'Now go wild.'); }],
  ['Change the look in Tunii', 'Tunii > Look and feel has presets plus sliders for gaps, borders, corners, blur, see-through windows and animations.', 'Open Tunii', () => call('launch', 'tunii')],
  ['Change the wallpaper', 'Decorii sets pictures or live video wallpapers, and the whole desktop takes its colors from it. Your wallpapers live in <code>~/Wallpapers</code>.', 'Open Decorii', () => call('launch', 'decorii')],
  ['Edit the config by hand', 'Everything else lives in <code>~/.config/hypr/hyprland.lua</code>: keys, rules, animations. Change something, save with Ctrl+O, and Hyprland updates instantly. Tunii\'s choices are in <code>tunii.lua</code> next to it.', 'Open the config', () => call('editConfig')],
  ['What are dotfiles?', 'Your whole look is a handful of plain text files in <code>~/.config</code>, one folder per app. They\'re called dotfiles because the old ones start with a dot, like <code>~/.bashrc</code>. Since they\'re just text, people share their setups on GitHub.', null, null],
  ['Borrow someone else\'s setup', 'Back up first. Read the setup\'s README, then copy one folder at a time into <code>~/.config</code> so you know what changed what. Most are made for Arch: their install scripts won\'t run here, but the config files usually do.', 'Browse Hyprland setups', () => call('open', 'https://github.com/topics/hyprland-dotfiles')],
  ['Showcase: Iridium Shell', 'A full desktop shell built on Quickshell: island bar, control center, launcher, lock screen, wallpaper picker and gaming panel. Made by Sarods2D, free under the MIT license. To try it, run <code>torii-iridium</code> in a terminal; <code>torii-iridium --undo</code> brings Torii\'s look back.', 'See Iridium Shell', () => call('open', 'https://github.com/sarodscommits/IridumShell-IridiumDots')],
  ['Get ideas', 'The Hyprland wiki explains every setting with examples.', 'Open the Hyprland wiki', () => call('open', 'https://wiki.hypr.land')],
  ['Undo', 'Didn\'t like where it went? This puts your newest backup back.', 'Restore the backup', async () => { const n = await call('restore'); toast(`Restored ~/${n}`, 'Hyprland reloads by itself'); }],
];

function rice(v) {
  v.append(h('<div class="head"><div><h1>Make it yours</h1><p>Ricing means making the desktop look and feel exactly how you want. Nothing here can break Torii: back up, experiment, restore if you don\'t like it.</p></div></div>'));
  const box = h('<div class="box steps"></div>');
  STEPS.forEach(([title, body, label, fn], i) => {
    const s = h(`<div class="step"><div class="n">${i + 1}</div><div class="l"><b>${esc(title)}</b><p>${body}</p></div></div>`);
    if (label) {
      const b = h(`<button class="btn small">${esc(label)}</button>`);
      b.onclick = () => Promise.resolve(fn()).catch(e => toast('Didn\'t work', String(e), true));
      s.append(b);
    }
    box.append(s);
  });
  v.append(box);
}

// ---------- lessons: one step at a time, in a practice folder that can't hurt anything ----------
async function lessons(v) {
  v.append(h('<div class="head"><div><h1>Lessons</h1><p>Learn the terminal by doing it. Each lesson gives you a practice folder with a few files in it. Type real commands; nothing outside that folder can be touched, so mistakes are free.</p></div></div>'));
  const grid = h('<div class="grid lessons"></div>');
  (await call('lessons')).forEach((l, i) => {
    const b = h(`<button class="box lesson"><div class="n">${i + 1}</div><div class="l"><b>${esc(l.title)}</b><small>${esc(l.about)}</small><small class="meta">${l.steps} steps${l.done ? ` · ${icon('check')} done` : ''}</small></div></button>`);
    if (l.done) b.classList.add('done');
    b.onclick = () => { v.innerHTML = ''; lesson(v, l.id).catch(e => { toast('Couldn\'t start the lesson', String(e), true); v.innerHTML = ''; lessons(v); }); };
    grid.append(b);
  });
  v.append(grid);
}

async function lesson(v, id) {
  const L = await call('lessonStart', id);
  let step = 0;
  const back = h(`<button class="btn small">Back to lessons</button>`);
  back.onclick = () => { v.innerHTML = ''; lessons(v); };
  const again = h(`<button class="btn small">${icon('refresh')}Start over</button>`);
  again.onclick = () => { v.innerHTML = ''; lesson(v, id); };
  const top = h(`<div class="head"><div><h1>${esc(L.title)}</h1><p>Type each command in the box and press Enter. Stuck? Press the hint to fill it in.</p></div></div>`);
  top.append(h('<div style="display:flex;gap:8px"></div>'));
  top.lastElementChild.append(again, back);
  const wrap = h('<div class="lesson-wrap"></div>');
  const steps = h('<div class="box lsteps"></div>');
  const right = h('<div></div>');
  const term = h('<div class="term"><div class="log"></div><form><span class="ps"></span><input autocomplete="off" spellcheck="false" aria-label="Type a command"></form></div>');
  const tree = h('<div class="box tree"><h3>Practice folder</h3><div class="files"></div></div>');
  right.append(term, tree);
  wrap.append(steps, right);
  v.append(top, wrap);
  const log = term.querySelector('.log'), input = term.querySelector('input'), ps = term.querySelector('.ps');
  term.addEventListener('mousedown', e => { if (e.target !== input && !window.getSelection().toString()) { e.preventDefault(); input.focus(); } });   // click anywhere in the box to type
  const prompt = cwd => { ps.textContent = `practice${cwd ? '/' + cwd : ''} $`; };
  const paintTree = (files, cwd) => {
    const f = tree.querySelector('.files');
    f.innerHTML = files.length ? '' : '<small style="color:var(--faint)">Empty</small>';
    files.forEach(p => {
      const depth = p.replace(/\/$/, '').split('/').length - 1, dir = p.endsWith('/');
      const name = p.replace(/\/$/, '').split('/').pop() + (dir ? '/' : '');
      f.append(h(`<div class="f ${dir ? 'dir' : ''} ${dir && p === cwd + '/' ? 'here' : ''}" style="padding-left:${depth * 16}px">${icon(dir ? 'folder' : 'list')}${esc(name)}</div>`));
    });
  };
  const paintSteps = () => {
    steps.innerHTML = '';
    L.steps.forEach((s, i) => {
      const el = h(`<div class="ls ${i < step ? 'ok' : i === step ? 'now' : 'later'}"><div class="n">${i < step ? icon('check') : i + 1}</div><div class="l"><p>${s.say}</p></div></div>`);
      if (i === step) {
        const hint = h(`<button class="hint mono">${esc(s.try)}</button>`);
        hint.title = 'Put it in the box';
        hint.onclick = () => { input.value = s.try; input.focus(); };
        el.querySelector('.l').append(hint);
      }
      steps.append(el);
    });
    if (step >= L.steps.length) steps.append(h(`<div class="finished"><b>Lesson done</b><small>Every command here works the same in a real terminal. Try another lesson, or open a terminal from Your Torii apps.</small></div>`));
  };
  prompt(L.cwd); paintTree(L.files, L.cwd); paintSteps();
  const history = []; let hi = 0;
  input.addEventListener('keydown', e => {
    if (e.key === 'ArrowUp' && hi > 0) { input.value = history[--hi]; e.preventDefault(); }
    if (e.key === 'ArrowDown') { hi = Math.min(history.length, hi + 1); input.value = history[hi] || ''; e.preventDefault(); }
  });
  term.querySelector('form').onsubmit = async e => {
    e.preventDefault();
    const line = input.value.trim();
    input.value = '';
    if (!line) return;
    history.push(line); hi = history.length;
    log.append(h(`<div class="cmdline"><span class="ps">${esc(ps.textContent)}</span> ${esc(line)}</div>`));
    if (line === 'clear') { log.innerHTML = ''; return; }
    try {
      const r = await call('lessonRun', { id, step: Math.min(step, L.steps.length - 1), line });
      if (r.out) log.append(h(`<pre class="${r.ok ? '' : 'err'}">${esc(r.out)}</pre>`));
      prompt(r.cwd); paintTree(r.files, r.cwd);
      if (r.passed && step < L.steps.length) { step++; paintSteps(); if (r.finished) toast('Lesson done', 'Nice work.'); }
    } catch (err) { log.append(h(`<pre class="err">${esc(String(err).replace(/^Error: /, ''))}</pre>`)); }
    log.scrollTop = log.scrollHeight;
  };
  input.focus();
}

(async () => {
  // a broken commands file must not leave a blank window: no commands, but every page still works
  commands = await call('commands').catch(() => null);
  if (!Array.isArray(commands)) { commands = []; toast('Couldn\'t load the command list', 'Lessons and your apps still work', true); }
  const cats = [...new Set(commands.map(c => c.cat))];
  const pages = { home, lessons, rice, search: v => list(v, `Results for "${q.value.trim()}"`, '', find(q.value)) };
  const box = document.getElementById('cats');
  for (const cat of cats) {
    const id = `cat:${cat}`;
    box.append(h(`<button class="nav" data-page="${esc(id)}">${icon(CAT_ICON[cat] || 'term')}${esc(cat)}<em>${commands.filter(c => c.cat === cat).length}</em></button>`));
    pages[id] = v => list(v, cat, 'Each card says what the command does. Try it runs a safe example right here.', commands.filter(c => c.cat === cat));
  }
  const go = nav(pages);
  call('rank').then(paintRank).catch(() => {});
  const q = document.getElementById('q');
  const words = s => s.toLowerCase().split(/\s+/).filter(Boolean);
  const find = s => commands.filter(c => words(s).every(w => `${c.cmd} ${c.what} ${c.pic} ${c.cat}`.toLowerCase().includes(w)));
  let t;
  q.addEventListener('input', () => { clearTimeout(t); t = setTimeout(() => q.value.trim() ? go('search') : go('home'), 200); });
  document.addEventListener('keydown', e => { if (e.key === '/' && !e.target.closest('input, textarea, [contenteditable]')) { e.preventDefault(); q.focus(); } });
})();
