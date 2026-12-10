// Tunii: the page. Backend channels: look, set, preset, displays, setDisplay, keepDisplay, night, sound, setSink, setVolume,
// bluetooth, btPower, btConnect, btScan, btPair, input, power, setPower, setBrightness, shortcuts, startup, setStartup,
// defaults, setDefault, decorii, idle, setIdle.
const { call, h, esc, toast, nav, icon } = torii;
document.querySelectorAll('[data-i]').forEach(s => { s.outerHTML = icon(s.dataset.i); });

const fail = what => e => toast(what, String(e), true);
const head = (title, sub) => h(`<div class="head"><div><h1>${title}</h1><p>${sub}</p></div></div>`);

// one settings row: label, hint, and a control on the right
const row = (label, hint, control) => {
  const r = h(`<div class="set"><div class="l"><b>${esc(label)}</b>${hint ? `<small>${esc(hint)}</small>` : ''}</div></div>`);
  r.append(control);
  return r;
};
const toggle = (on, change) => {
  const b = h(`<button class="switch${on ? ' on' : ''}" role="switch" aria-checked="${!!on}"></button>`);
  b.onclick = () => { const v = b.classList.toggle('on'); b.setAttribute('aria-checked', v); change(v); };
  return b;
};
// a slider that saves once you stop moving it
const slider = (value, min, max, step, change, show = v => v) => {
  const wrap = h(`<div style="display:flex;align-items:center;gap:10px"><input type="range" min="${min}" max="${max}" step="${step}" value="${value}"><output></output></div>`);
  const r = wrap.querySelector('input'), o = wrap.querySelector('output');
  let t;
  const paint = () => { r.style.setProperty('--p', `${(r.value - min) / (max - min) * 100}%`); o.textContent = show(+r.value); };
  r.oninput = () => { paint(); clearTimeout(t); t = setTimeout(() => change(+r.value), 250); };
  paint();
  return wrap;
};
// hours and minutes as two lists: WebKitGTK has no time picker for <input type=time>
const timePick = (value, change) => {
  let [hh, mm] = value.split(':');
  const two = n => String(n).padStart(2, '0');
  const w = h('<div style="display:flex;align-items:center;gap:6px"></div>');
  w.append(select(Array.from({ length: 24 }, (_, i) => [two(i), two(i)]), hh, v => { hh = v; change(`${hh}:${mm}`); }), ':',
    select(['00', '15', '30', '45'].map(x => [x, x]), mm, v => { mm = v; change(`${hh}:${mm}`); }));
  return w;
};
const select = (items, value, change) => {
  const s = h('<select></select>');
  items.forEach(([id, label]) => s.append(new Option(label, id, false, id === value)));
  s.onchange = () => change(s.value);
  return s;
};
const seg = (items, value, change) => {
  const s = h('<div class="seg"></div>');
  items.forEach(([id, label]) => {
    const b = h(`<button class="${id === value ? 'on' : ''}">${esc(label)}</button>`);
    b.onclick = () => { s.querySelectorAll('button').forEach(x => x.classList.toggle('on', x === b)); change(id); };
    s.append(b);
  });
  return s;
};
const set = (k, v) => call('set', { [k]: String(v) }).catch(fail('Not saved'));

// ---------- look and feel ----------
const PRESETS = [
  ['torii', 'Torii', 'Gaps, soft corners, blur', { go: '6px', gi: '4px', rd: '5px', bd: '2px' }],
  ['soft', 'Soft', 'Big gaps, round, see-through', { go: '9px', gi: '6px', rd: '9px', bd: '2px' }],
  ['minimal', 'Minimal', 'No gaps, square, no effects', { go: '0', gi: '1px', rd: '0', bd: '1px' }],
  ['performance', 'Performance', 'No blur, shadows or animations', { go: '3px', gi: '3px', rd: '3px', bd: '2px' }],
];
const LABELS = {
  gaps_in: ['Gap between windows', 'px'], gaps_out: ['Gap around the screen edge', 'px'], border_size: ['Border', 'px'], rounding: ['Corner rounding', 'px'],
  active_opacity: ['Focused window opacity', '%'], inactive_opacity: ['Other windows opacity', '%'],
  blur: ['Blur behind see-through windows', 'Costs a little GPU'], blur_size: ['Blur strength', ''], blur_passes: ['Blur smoothness', 'More passes look smoother and cost more'],
  shadow: ['Window shadows', ''], dim_inactive: ['Dim windows you\'re not using', ''], animations: ['Animations', 'Off feels snappier on slow machines'],
};

async function look(v) {
  v.append(head('Look and feel', 'How windows look. Pick a starting point, then fine-tune; the desktop updates as you go.'));
  const grid = h('<div class="grid presets"></div>');
  v.append(grid);
  const body = h('<div></div>');
  v.append(body);
  for (const [id, name, sub, d] of PRESETS) {
    const b = h(`<button class="preset"><div class="demo" style="--go:${d.go};--gi:${d.gi};--rd:${d.rd};--bd:${d.bd}"><i></i><i></i></div><b>${name}</b><small>${sub}</small></button>`);
    b.onclick = async () => { try { paint(await call('preset', id)); toast(`${name} look applied`); } catch (e) { fail('Not applied')(e); } };
    grid.append(b);
  }
  const paint = st => {
    body.innerHTML = '';
    const sec = (title, keys) => {
      body.append(h(`<h2 class="sec">${title}</h2>`));
      const box = h('<div class="box"></div>');
      for (const k of keys) {
        const s = st[k], [label, unit] = LABELS[k];
        if (s.kind === 'bool') box.append(row(label, unit, toggle(s.value, on => set(k, on))));
        else if (unit === '%') box.append(row(label, '', slider(s.value, s.min, s.max, 0.01, x => set(k, x.toFixed(2)), x => `${Math.round(x * 100)}%`)));
        else box.append(row(label, unit === 'px' ? '' : unit, slider(s.value, s.min, s.max, 1, x => set(k, x), x => unit === 'px' ? `${x}px` : x)));
      }
      body.append(box);
    };
    sec('Windows', ['gaps_in', 'gaps_out', 'border_size', 'rounding']);
    const lay = body.lastElementChild;
    lay.append(row('Layout', 'Spiral splits each new window in two; Main keeps one big window on the left; Scroll puts windows in a row you slide along; One at a time shows a single window full size', seg([['dwindle', 'Spiral'], ['master', 'Main + stack'], ['scrolling', 'Scroll'], ['monocle', 'One at a time']], st.layout, x => set('layout', x))));
    sec('See-through and blur', ['active_opacity', 'inactive_opacity', 'blur', 'blur_size', 'blur_passes']);
    sec('Effects', ['shadow', 'dim_inactive', 'animations']);
    body.append(h('<h2 class="sec">Pointer and colors</h2>'));
    const box = h('<div class="box"></div>');
    box.append(row('Pointer size', 'Applies to apps you open from now on', slider(st.cursor_size, 16, 64, 8, x => set('cursor_size', x), x => `${x}px`)));
    box.append(row('Hide the pointer when it stops', 'Out of the way while you read or watch', seg([[0, 'Never'], [3, 'After 3 s'], [10, 'After 10 s']], st.hide_cursor.value, x => set('hide_cursor', x))));
    const deco = h(`<button class="btn small">Open Decorii</button>`);
    deco.onclick = () => call('decorii');
    box.append(row('Wallpaper and colors', 'Borders, apps, lock screen and terminal take their colors from your wallpaper', deco));
    body.append(box);
  };
  paint(await call('look'));
}

// ---------- display ----------
async function display(v) {
  v.append(head('Display', 'Resolution, refresh rate and size. If a change leaves the screen unreadable, it goes back by itself after 15 seconds.'));
  const d = await call('displays');
  if ((d.displays || []).length > 1) {
    const sw = h('<button class="btn">Swap left and right</button>');
    sw.onclick = async () => { sw.disabled = true; try { await call('swapDisplays'); toast('Screens swapped'); } catch (e) { fail('Not swapped')(e); } sw.disabled = false; };
    v.append(h('<div class="box"></div>'));
    v.lastElementChild.append(row('Screens in the wrong order?', 'Swaps which one is on the left, and the mouse path between them', sw));
  }
  for (const m of d.displays || []) {
    v.append(h(`<h2 class="sec">${esc(m.label)}<small>${esc(m.name)}</small></h2>`));
    const box = h('<div class="box"></div>');
    let mode = m.current, scale = m.scale;
    box.append(row('Resolution and refresh rate', '', select(m.modes.map(x => [x.id, x.label]), m.current, x => { mode = x; apply(); })));
    const scales = [1, 1.25, 1.5, 1.75, 2].map(x => [String(x), `${x * 100}%`]);
    box.append(row('Size of everything', 'Bigger is easier to read', select(scales, String(m.scale), x => { scale = +x; apply(); })));
    async function apply() {
      try { await call('setDisplay', { output: m.name, mode, scale }); } catch (e) { return fail('Not changed')(e); }
      document.querySelectorAll('.keep-box').forEach(k => k.remove());   // one "Keep this?" at a time
      const keep = h('<div class="box keep-box" style="margin-top:12px;display:flex;align-items:center;gap:12px"><div style="flex:1"><b>Keep this?</b><small style="display:block;color:var(--dim)">Going back in <span>15</span> s</small></div><button class="btn small">Go back</button><button class="btn small primary">Keep</button></div>');
      box.after(keep);
      let n = 15;
      const t = setInterval(() => { n--; keep.querySelector('span').textContent = n; if (n <= 0) { clearInterval(t); keep.remove(); toast('Went back to the old setting'); } }, 1000);
      keep.querySelector('.primary').onclick = async () => { clearInterval(t); await call('keepDisplay'); keep.remove(); toast('Kept'); };
      keep.querySelector('.btn:not(.primary)').onclick = () => { clearInterval(t); keep.remove(); call('setDisplay', { output: m.name, mode: m.current, scale: m.scale }).then(() => call('keepDisplay')); };
    }
    v.append(box);
  }
  v.append(h('<h2 class="sec">Night light</h2>'));
  const box = h('<div class="box"></div>');
  let on = !!d.night, sched = !!(d.nightFrom && d.nightTo), from = d.nightFrom || '20:00', to = d.nightTo || '07:00', warmth = d.night ? +d.night : 3800;
  const apply = () => call('night', on ? { temp: warmth, from: sched ? from : '', to: sched ? to : '' } : null).catch(fail('Night light'));
  const sw = toggle(on, v => { on = v; apply(); });
  const s = slider(warmth, 1000, 6500, 50, x => { warmth = x; if (on) apply(); }, x => `${x}K`);
  s.classList.add('wide');
  const times = row('Schedule', 'Warm from the first time until the second', (() => { const w = h('<div style="display:flex;align-items:center;gap:10px"></div>'); w.append('From', timePick(from, v => { from = v; if (on) apply(); }), 'to', timePick(to, v => { to = v; if (on) apply(); })); return w; })());
  times.hidden = !sched;
  box.append(row('Night light', 'A warmer screen that\'s easier on the eyes at night', sw),
    row('When', 'All the time, or only between two times', seg([[0, 'All the time'], [1, 'On a schedule']], sched ? 1 : 0, x => { sched = !!+x; times.hidden = !sched; if (on) apply(); })),
    times, row('Warmth', 'Left is warmer and more orange', s));
  v.append(box);
  v.append(h('<h2 class="sec">Gaming</h2>'));
  const g = h('<div class="box"></div>');
  const lk = await call('look');
  g.append(row('Adaptive sync (FreeSync, G-Sync)', 'The screen waits for each frame: no tearing, no stutter. Needs a screen that supports it', seg([[0, 'Off'], [2, 'Fullscreen games'], [1, 'Always']], lk.vrr.value, x => set('vrr', x))));
  v.append(g);
}

// ---------- sound ----------
async function sound(v) {
  v.append(head('Sound', 'Where sound plays and how loud.'));
  const s = await call('sound');
  const box = h('<div class="box"></div>');
  if (!s.sinks.length) box.append(h('<div class="empty"><h3>No speakers or headphones found</h3><p>Mendii can check the sound system for you.</p></div>'));
  else {
    const def = s.sinks.find(x => x.default) || s.sinks[0];
    box.append(row('Play sound through', '', select(s.sinks.map(x => [x.id, x.name]), def.id, id => call('setSink', id).catch(fail('Not changed')))));
    box.append(row('Volume', '', slider(s.volume ?? 50, 0, 150, 1, x => call('setVolume', x).catch(fail('Not changed')), x => `${x}%`)));
  }
  v.append(box);
}

// ---------- bluetooth ----------
async function bluetooth(v) {
  v.append(head('Bluetooth', 'Headphones, controllers and keyboards.'));
  const box = h('<div class="box"><div class="spinner"></div></div>');
  v.append(box);
  const paint = async () => {
    const b = await call('bluetooth');
    box.innerHTML = '';
    if (!b.present) { box.append(h('<div class="empty"><h3>No Bluetooth on this computer</h3><p>A USB Bluetooth adapter works if you need one.</p></div>')); return; }
    box.append(row('Bluetooth', '', toggle(b.on, on => call('btPower', on).then(paint, fail('Not changed')))));
    for (const d of b.devices) {
      const btn = h(`<button class="btn small">${d.connected ? 'Disconnect' : 'Connect'}</button>`);
      btn.onclick = async () => { btn.disabled = true; btn.textContent = d.connected ? 'Disconnecting' : 'Connecting'; try { await call('btConnect', { mac: d.mac, on: !d.connected }); } catch (e) { fail(`${d.name}`)(e); } paint(); };
      box.append(row(d.name, d.connected ? 'Connected' : 'Not connected', btn));
    }
    if (b.on) {
      const scan = h(`<button class="btn small">${icon('search')}Find new devices</button>`);
      scan.onclick = async () => {
        scan.disabled = true; scan.textContent = 'Looking for 10 seconds';
        const found = await call('btScan').catch(e => { fail('Couldn\'t look')(e); return []; });
        scan.disabled = false; scan.innerHTML = `${icon('search')}Find new devices`;   // stays, so you can look again
        box.querySelectorAll('.found').forEach(r => r.remove());   // a new look replaces the last list
        if (!found.length) toast('Nothing new found', 'Is it in pairing mode?');
        for (const d of found) {
          const p = h('<button class="btn small primary">Pair</button>');
          p.onclick = async () => { p.disabled = true; p.textContent = 'Pairing'; try { await call('btPair', d.mac); toast(`${d.name} is connected`); } catch (e) { fail(`Couldn't pair ${d.name}`)(e); } paint(); };
          const r = row(d.name, 'New', p); r.classList.add('found');
          box.append(r);
        }
      };
      box.append(row('Add a device', 'Put it in pairing mode first', scan));
    }
  };
  await paint();
}

// ---------- input ----------
async function input(v) {
  v.append(head('Mouse and keyboard', 'Pointer speed, scrolling and keyboard layout.'));
  const s = await call('input');
  const box = h('<div class="box"></div>');
  box.append(row('Pointer speed', '', slider(s.sensitivity, -1, 1, 0.05, x => set('sensitivity', x.toFixed(2)), x => (x > 0 ? '+' : '') + x.toFixed(2))));
  box.append(row('Natural scrolling', 'Content follows your fingers, like a phone (touchpads)', toggle(s.natural, on => set('natural_scroll', on))));
  box.append(row('Mouse acceleration', 'Off: the pointer moves the same distance however fast you move. Most players turn it off for aiming', toggle(s.accel, on => set('mouse_accel', on))));
  box.append(row('Focus follows the mouse', 'The window under the pointer gets the keyboard, no click needed', toggle(s.follow, on => set('follow_mouse', on))));
  v.append(box);
  v.append(h('<h2 class="sec">Keyboard</h2>'));
  const kb = h('<div class="box"></div>');
  kb.append(row('Keyboard layout', '', select(s.layouts.map(l => [l.id, l.name]), s.layout, x => set('kb_layout', x))));
  kb.append(row('Repeat delay', 'How long to hold a key before it repeats', slider(s.repeatDelay, 150, 1000, 50, x => set('repeat_delay', x), x => `${x} ms`)));
  kb.append(row('Repeat speed', 'Letters per second while held', slider(s.repeatRate, 10, 80, 5, x => set('repeat_rate', x), x => `${x}/s`)));
  kb.append(row('Try it', '', h('<input class="field" placeholder="Hold a key here" style="width:220px">')));
  v.append(kb);
}

// ---------- power ----------
async function power(v) {
  v.append(head('Power', 'Speed versus battery, brightness, and when the screen locks and sleeps.'));
  const p = await call('power');
  const box = h('<div class="box"></div>');
  const names = { 'power-saver': 'Power saver', balanced: 'Balanced', performance: 'Performance' };
  const modes = (p.modes && p.modes.length ? p.modes : Object.keys(names)).map(m => [m, names[m]]);
  if (p.mode) box.append(row('Power mode', modes.some(m => m[0] === 'performance') ? 'Performance is best for games, Power saver for battery' : 'Power saver for battery. This PC has no Performance mode', seg(modes, p.mode, m => call('setPower', m).catch(fail('Not changed')))));
  if (p.brightness != null) box.append(row('Screen brightness', '', slider(p.brightness, 5, 100, 1, x => call('setBrightness', x).catch(fail('Not changed')), x => `${x}%`)));
  if (box.children.length) v.append(box);
  v.append(h('<h2 class="sec">Lock and sleep</h2>'));
  let idle = await call('idle');
  const ib = h('<div class="box"></div>');
  const save = patch => call('setIdle', Object.assign(idle, patch)).then(x => { idle = x; }, fail('Not saved'));
  const mins = (key, label, hint, opts) => ib.append(row(label, hint, seg(opts.map(m => [m, m ? (m >= 60 ? `${m / 60} h` : `${m} min`) : 'Never']), idle[key], m => save({ [key]: m }))));
  mins('dim', 'Dim the screen after', '', [0, 2, 5, 10]);
  mins('lock', 'Lock after', 'Asks for your password to come back', [0, 5, 10, 30]);
  mins('off', 'Turn the screen off after', '', [0, 5, 10, 30]);
  mins('sleep', 'Sleep after', 'Games and videos keep the computer awake while they play', [0, 30, 60, 120]);
  ib.append(row('Lock before sleeping', '', toggle(idle.lockOnSleep, on => save({ lockOnSleep: on }))));
  v.append(ib);
}

// ---------- apps ----------
async function startup(v) {
  v.append(head('Startup apps', 'Apps that open by themselves when you log in. Fewer means a faster start.'));
  const s = await call('startup');
  const on = new Set(s.on);
  const box = h('<div class="box applist"></div>');
  for (const a of s.apps) box.append(row(a.name, '', toggle(on.has(a.id), x => { x ? on.add(a.id) : on.delete(a.id); call('setStartup', [...on]).catch(fail('Not saved')); })));
  v.append(box);
}

async function defaults(v) {
  v.append(head('Default apps', 'Which app opens links and folders.'));
  const box = h('<div class="box"></div>');
  v.append(box);
  const paint = d => {
    box.innerHTML = '';
    const pick = (kind, label, list, cur) => {
      const items = list.map(a => [a.id, a.name]);
      if (cur && !items.some(i => i[0] === cur)) items.unshift([cur, cur]);
      if (!items.length) return;
      box.append(row(label, '', select(items, cur, id => call('setDefault', { kind, id }).then(paint, fail('Not changed')))));
    };
    pick('browser', 'Web browser', d.browsers || [], d.browser);
    pick('files', 'Files', d.fileManagers || [], d.files);
  };
  paint(await call('defaults'));
}

async function keys(v) {
  v.append(head('Shortcuts', 'Every key combo the desktop knows. Change them in ~/.config/hypr/hyprland.lua.'));
  const list = await call('shortcuts');
  const box = h('<div class="box"></div>');
  for (const k of list) box.append(h(`<div class="key"><div>${k.keys.map(x => `<kbd>${esc(x)}</kbd>`).join('')}</div><span title="${esc(k.what)}">${esc(k.what)}</span></div>`));
  v.append(box);
}

nav({ look, display, sound, bluetooth, input, power, startup, defaults, keys });
