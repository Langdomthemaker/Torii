// Decorii for Windows: live wallpapers (Steam Workshop, MotionBGs, MoeWalls). Electron main process.
const { app, BrowserWindow, ipcMain, dialog, shell, nativeTheme } = require('electron');
const fs = require('fs');
const path = require('path');
const P = require('./lib/paths');
const L = require('./lib/library');
const E = require('./lib/engine');
const D = require('./lib/downloader');

app.setName('Decorii');
app.setAppUserModelId('org.torii.Decorii');
if (!app.requestSingleInstanceLock()) app.exit(0);
app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.focus(); } });
nativeTheme.themeSource = 'dark'; // Prism's look is dark glass

let win;
const send = (ch, data) => { if (win && !win.isDestroyed()) win.webContents.send(ch, data); };

function propsFor(uid) {
  const st = E.state();
  st.props = st.props || {};
  return st.props[uid] || {};
}

function withProps(item) {
  const props = propsFor(item.uid);
  return Object.keys(props).length ? { ...item, props } : item;
}

function createWindow() {
  win = new BrowserWindow({
    width: 1380, height: 860, minWidth: 980, minHeight: 640,
    // Windows 11 acrylic = the frosted glass Prism gets from Hyprland's blur; the page paints its tinted glass on top
    frame: false, backgroundColor: '#00000000', backgroundMaterial: 'acrylic',
    title: 'Decorii', icon: path.join(__dirname, 'renderer/icon.png'),
    show: !process.env.PRISM_HIDDEN, autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true, sandbox: false,
      autoplayPolicy: 'no-user-gesture-required',
      backgroundThrottling: true,
      offscreen: !!process.env.PRISM_HIDDEN,
    },
  });
  win.loadFile(path.join(__dirname, 'renderer/index.html'));
  win.webContents.setAudioMuted(true); // hover previews never make sound
  win.webContents.setWindowOpenHandler(({ url }) => { shell.openExternal(url); return { action: 'deny' }; });
  if (process.env.PRISM_SHOT) require('./dev/shot').run(win, process.env.PRISM_SHOT, (process.env.PRISM_VIEWS || 'library').split(','));
  win.on('focus', () => send('focus', true));
  win.on('blur', () => send('focus', false));
}

E.bus.on('change', s => send('state', s));
D.bus.on('progress', j => send('progress', j));
D.bus.on('library', () => send('library-changed'));

// Pick up files added to Pictures\\Wallpapers by hand.
let libT;
const libChanged = () => { clearTimeout(libT); libT = setTimeout(() => send('library-changed'), 600); };
L.setThumbListener(libChanged);
try { fs.watch(P.WALLPAPERS, (ev, name) => { if (name && !name.startsWith('.')) libChanged(); }); } catch {}
D.bus.on('steam-ready', uid => send('steam-ready', uid));

const handlers = {
  init: () => ({ state: E.publicState(), monitors: E.monitors(), library: L.scan(), sources: Object.values(D.SOURCES).map(s => ({ id: s.id, name: s.name })) }),
  library: () => L.scan(),
  monitors: () => E.monitors(),
  browse: async (_, { source, ...opts }) => {
    const src = D.SOURCES[source];
    if (!src) throw new Error('Unknown source');
    const r = await src.list(opts);
    const have = new Set(L.scan().map(i => i.uid));
    r.items.forEach(i => { i.installed = have.has(i.uid) || (source === 'workshop' && D.steamInstalled(i.remoteId)); });
    return r;
  },
  apply: (_, { item, outputs, span }) => {
    // Remote item that is already downloaded: use the local copy
    if (!item.file && !item.dir) {
      const local = L.scan().find(i => i.uid === item.uid);
      if (!local) throw new Error('Download it first');
      item = local;
    }
    return E.apply(withProps(item), outputs, { span: !!span });
  },
  stop: (_, outputs) => E.stop(outputs),
  restore: () => E.restore({ onlyDead: true }),
  settings: (_, patch) => E.setSettings(patch),
  favorite: (_, uid) => E.toggleFavorite(uid),
  download: (_, item) => D.download(item, E.state().settings),
  cancel: (_, uid) => D.cancel(uid),
  // one item or a list; workshop items are also unsubscribed in Steam
  remove: async (_, items) => {
    items = Array.isArray(items) ? items : [items];
    const uids = new Set(items.map(i => i.uid));
    const st = E.state();
    const live = Object.entries(st.outputs).filter(([, it]) => uids.has(it.uid)).map(([o]) => o);
    if (live.length) E.stop(live);
    const errors = [];
    for (const it of items) { try { L.remove(it); } catch (e) { errors.push(`${it.title}: ${e.message}`); } }
    const ws = items.filter(i => i.source === 'workshop' && /^ws:/.test(i.uid)).map(i => String(i.remoteId || i.uid.slice(3)));
    const unsubscribed = ws.length ? await D.steamUnsubscribe(ws) : true;
    return { library: L.scan(), errors, unsubscribed };
  },
  importFiles: async () => {
    const r = await dialog.showOpenDialog(win, {
      title: 'Import wallpapers', properties: ['openFile', 'multiSelections'],
      filters: [{ name: 'Wallpapers', extensions: ['mp4', 'webm', 'mkv', 'jpg', 'jpeg', 'png', 'webp'] }],
    });
    for (const f of r.filePaths || []) await L.importFile(f);
    return L.scan();
  },
  openExternal: (_, url) => { if (/^(https?|steam):\/\//.test(url)) shell.openExternal(url); },
  openSteam: (_, id) => D.openSteam(`steam://url/CommunityFilePage/${id}`),
  showFolder: (_, item) => { if (item.file && !item.dir) shell.showItemInFolder(item.file); else if (item.dir) shell.openPath(item.dir); else shell.openPath(P.WALLPAPERS); },
  properties: (_, item) => {
    if (!item.dir) return { schema: {}, values: {} };
    let pj = {};
    try { pj = JSON.parse(fs.readFileSync(path.join(item.dir, 'project.json'), 'utf8').replace(/^﻿/, '')); } catch {}
    const schema = (pj.general && pj.general.properties) || {};
    return { schema, values: propsFor(item.uid), description: pj.description || '' };
  },
  setProperties: (_, { item, values }) => {
    const st = E.state();
    st.props = st.props || {};
    st.props[item.uid] = values;
    for (const it of Object.values(st.outputs)) if (it.uid === item.uid) it.props = values;
    E.saveState();
    if (Object.values(st.outputs).some(it => it.uid === item.uid)) E.restore();
    return E.publicState();
  },
  log: (_, out) => E.logTail(out),
  win: (_, cmd) => {
    if (cmd === 'min') win.minimize();
    else if (cmd === 'max') win.isMaximized() ? win.unmaximize() : win.maximize();
    else if (cmd === 'close') win.close();
  },
};
for (const [ch, fn] of Object.entries(handlers)) ipcMain.handle(ch, fn);

app.whenReady().then(createWindow);
app.on('window-all-closed', () => app.quit()); // wallpapers keep running: renderers are detached
