// Downloads for web sources + Steam handoff for Workshop items.
const fs = require('fs');
const path = require('path');
const EventEmitter = require('events');
const P = require('./paths');
const L = require('./library');
const { UA } = require('./http');

const SOURCES = {
  motionbgs: require('./sources/motionbgs'),
  moewalls: require('./sources/moewalls'),
  workshop: require('./sources/workshop'),
};

const bus = new EventEmitter();
const jobs = new Map(); // uid -> { uid, title, received, total, state, error, ctrl }

function pub(job) {
  const { ctrl, ...rest } = job;
  bus.emit('progress', rest);
}

async function fetchTo(url, out, headers, onChunk, signal) {
  const res = await fetch(url, { headers: { 'User-Agent': UA, ...headers }, redirect: 'follow', signal });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  const total = +res.headers.get('content-length') || 0;
  // hidden .part so Quickshell's picker never lists half-written files
  const tmp = path.join(path.dirname(out), '.' + path.basename(out) + '.part');
  const ws = fs.createWriteStream(tmp);
  let received = 0;
  try {
    for await (const chunk of res.body) {
      received += chunk.length;
      if (!ws.write(chunk)) await new Promise(r => ws.once('drain', r));
      onChunk(received, total);
    }
    await new Promise((res2, rej) => ws.end(err => (err ? rej(err) : res2())));
  } catch (e) {
    ws.destroy();
    fs.rmSync(tmp, { force: true });
    throw e;
  }
  fs.renameSync(tmp, out);
  return { received, type: res.headers.get('content-type') || '' };
}

async function download(item, settings = {}) {
  if (item.source === 'workshop') return steamSubscribe(item);
  const src = SOURCES[item.source];
  if (!src) throw new Error(`Unknown source ${item.source}`);
  if (jobs.has(item.uid)) return { queued: true };
  const ctrl = new AbortController();
  const job = { uid: item.uid, title: item.title, thumb: item.thumb, received: 0, total: 0, state: 'resolving', ctrl };
  jobs.set(item.uid, job);
  pub(job);
  const dir = path.join(P.LIBRARY, L.safeName(item.uid));
  try {
    fs.mkdirSync(dir, { recursive: true });
    const r = await src.resolveDownload(item, { quality: settings.quality });
    job.state = 'downloading'; pub(job);
    const file = L.wallpaperPath(item.title, r.ext || 'mp4'); // ~/Wallpapers, shared with Quickshell
    let last = 0;
    await fetchTo(r.url, file, r.headers || {}, (rec, tot) => {
      job.received = rec; job.total = tot;
      const now = Date.now();
      if (now - last > 120) { last = now; pub(job); }
    }, ctrl.signal);
    // sanity: tiny files are error pages
    job.file = file;
    if (fs.statSync(file).size < 50 * 1024) throw new Error('Download was not a video (site may have changed)');
    job.state = 'finishing'; pub(job);
    const thumbOut = path.join(dir, 'thumb.jpg');
    try {
      await fetchTo(item.thumb, thumbOut, { Referer: item.page }, () => {}, AbortSignal.timeout(20000));
    } catch { await L.makeThumb(file, thumbOut); }
    const meta = {
      uid: item.uid, source: item.source, remoteId: item.remoteId, title: item.title, type: 'video',
      file, owned: true, page: item.page, tags: item.tags || [], quality: item.quality || '', added: Date.now(),
      size: fs.statSync(file).size, remoteThumb: item.thumb,
    };
    fs.writeFileSync(path.join(dir, 'meta.json'), JSON.stringify(meta, null, 2));
    job.state = 'done'; pub(job);
    jobs.delete(item.uid);
    bus.emit('library');
    return meta;
  } catch (e) {
    job.state = e.name === 'AbortError' ? 'cancelled' : 'error';
    job.error = e.message;
    pub(job);
    jobs.delete(item.uid);
    if (!fs.existsSync(path.join(dir, 'meta.json'))) {
      fs.rmSync(dir, { recursive: true, force: true });
      if (job.file) fs.rmSync(job.file, { force: true });
    }
    if (job.state === 'cancelled') return { cancelled: true };
    throw e;
  }
}

function cancel(uid) {
  const j = jobs.get(uid);
  if (j && j.ctrl) j.ctrl.abort();
}

// ── Steam Workshop ────────────────────────────────────────────────────
// Windows: open the item in Steam so the user clicks Subscribe (needs Wallpaper Engine on that
// account); Steam downloads it into workshop/content/431960 and we pick it up from there.
const watching = new Map(); // id -> { item, job, timer }

function steamInstalled(id) {
  return P.workshopDirs().some(d => fs.existsSync(path.join(d, String(id), 'project.json')));
}

function openSteam(url) {
  require('electron').shell.openExternal(url).catch(() => {});
}

function finish(id) {
  const w = watching.get(id);
  if (!w) return;
  watching.delete(id);
  clearInterval(w.timer);
  w.job.state = 'done'; w.job.received = w.job.total; pub(w.job);
  bus.emit('library');
  bus.emit('steam-ready', w.item.uid);
}

function steamSubscribe(item) {
  const id = item.remoteId;
  if (steamInstalled(id)) { bus.emit('library'); return { installed: true }; }
  if (watching.has(id)) return { steam: true };
  const job = { uid: item.uid, title: item.title, thumb: item.thumb, received: 0, total: item.size || 0, state: 'steam' };
  const w = { item, job };
  watching.set(id, w);
  pub(job);
  openSteam(`steam://url/CommunityFilePage/${id}`);
  const started = Date.now();
  w.timer = setInterval(() => {
    if (!watching.has(id)) return clearInterval(w.timer);
    if (steamInstalled(id)) finish(id);
    else if (Date.now() - started > 30 * 60 * 1000) {
      clearInterval(w.timer); watching.delete(id);
      job.state = 'error'; job.error = 'Steam never downloaded it (Subscribe needs Wallpaper Engine on your Steam account)'; pub(job);
    }
  }, 2500);
  return { steam: true };
}

function cancelSteam(uid) {
  const id = uid.replace(/^ws:/, '');
  const w = watching.get(id);
  if (w) {
    watching.delete(id);
    if (w.timer) clearInterval(w.timer);
    w.job.state = 'cancelled'; pub(w.job);
  }
}

// Unsubscribing needs the Steam API; on Windows the user does it on the item page.
const steamUnsubscribe = async () => false;

module.exports = { bus, download, steamUnsubscribe, cancel: uid => (uid.startsWith('ws:') ? cancelSteam(uid) : cancel(uid)), SOURCES, steamInstalled, openSteam };
