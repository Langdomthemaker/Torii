// Local library: Wallpaper Engine workshop subscriptions + Prism downloads + imports.
const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');
const { spawn } = require('child_process');
const P = require('./paths');

const VIDEO_EXT = /\.(mp4|webm|mkv|mov|avi|m4v|gif)$/i;
const IMAGE_EXT = /\.(jpe?g|png|webp|bmp)$/i;

const fileUrl = p => (p ? pathToFileURL(p).href : '');

function readJSON(f) {
  try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^﻿/, '')); } catch { return null; }
}

function scanWorkshop() {
  const out = [];
  for (const dir of P.workshopDirs()) {
    let entries = [];
    try { entries = fs.readdirSync(dir); } catch { continue; }
    for (const id of entries) {
      const d = path.join(dir, id);
      const pj = readJSON(path.join(d, 'project.json'));
      if (!pj) continue;
      const type = String(pj.type || '').toLowerCase() || (pj.file && VIDEO_EXT.test(pj.file) ? 'video' : 'scene');
      if (type === 'application' || type === 'preset') continue;
      const preview = pj.preview && fs.existsSync(path.join(d, pj.preview)) ? path.join(d, pj.preview) : '';
      let mtime = 0;
      try { mtime = fs.statSync(d).mtimeMs; } catch {}
      out.push({
        uid: `ws:${id}`,
        source: 'workshop',
        remoteId: id,
        title: pj.title || `Workshop ${id}`,
        type,
        installed: true,
        dir: d,
        file: type === 'video' && pj.file ? path.join(d, pj.file) : '',
        thumb: fileUrl(preview),
        previewVideo: '',
        page: `https://steamcommunity.com/sharedfiles/filedetails/?id=${id}`,
        tags: (pj.tags || []).filter(t => t && !/^(wallpaper|everyone)$/i.test(t)),
        rating: pj.contentrating || '',
        hasProps: !!(pj.general && pj.general.properties && Object.keys(pj.general.properties).length),
        added: mtime,
      });
    }
  }
  return out;
}

function scanLocal() {
  const out = [];
  let entries = [];
  try { entries = fs.readdirSync(P.LIBRARY); } catch {}
  for (const e of entries) {
    const d = path.join(P.LIBRARY, e);
    const meta = readJSON(path.join(d, 'meta.json'));
    if (!meta) continue;
    const target = meta.file || meta.dir; // dir = patched scene copy (see fixed/)
    if (!target || !fs.existsSync(target)) continue;
    const thumb = fs.existsSync(path.join(d, 'thumb.jpg')) ? path.join(d, 'thumb.jpg') : '';
    out.push({
      ...meta,
      installed: true,
      dir: meta.dir || d,
      thumb: thumb ? fileUrl(thumb) + `?v=${meta.added || 0}` : meta.thumb || '',
      previewVideo: meta.file ? fileUrl(meta.file) : '',
    });
  }
  return out;
}

// Files in Pictures\\Wallpapers that Decorii didn't download (top level only).
const FOLDER_EXT = /\.(mp4|webm|mkv|jpe?g|png|webp)$/i;
let thumbQueue = Promise.resolve();
const queued = new Set();
let onThumbs = () => {};

function thumbFor(file) {
  const own = path.join(P.CACHE, 'thumbs', Buffer.from(file).toString('base64url').slice(-40) + '.jpg');
  if (fs.existsSync(own)) return own;
  if (IMAGE_EXT.test(file)) return file;
  if (!queued.has(own)) {
    queued.add(own);
    thumbQueue = thumbQueue.then(() => makeThumb(file, own)).then(ok => { if (ok) onThumbs(); });
  }
  return '';
}

function scanFolder(known) {
  const out = [];
  let names = [];
  try { names = fs.readdirSync(P.WALLPAPERS); } catch {}
  for (const name of names) {
    if (name.startsWith('.') || !FOLDER_EXT.test(name)) continue;
    const file = path.join(P.WALLPAPERS, name);
    if (known.has(file)) continue;
    let st;
    try { st = fs.statSync(file); if (!st.isFile()) continue; } catch { continue; }
    const thumb = thumbFor(file);
    const video = VIDEO_EXT.test(name);
    out.push({
      uid: `dir:${name}`, source: 'folder', title: name.replace(/\.[^.]+$/, '').replace(/[-_]+/g, ' '),
      type: video ? 'video' : 'image', file, installed: true, size: st.size, added: st.mtimeMs, tags: [],
      thumb: thumb ? fileUrl(thumb) : '', previewVideo: video ? fileUrl(file) : '',
    });
  }
  return out;
}

function scan() {
  const local = scanLocal();
  const known = new Set(local.map(i => i.file));
  const items = [...local, ...scanFolder(known), ...scanWorkshop()];
  items.sort((a, b) => (b.added || 0) - (a.added || 0));
  return items;
}

function safeName(uid) { return uid.replace(/[^a-z0-9_-]+/gi, '_'); }

// "Cool Wallpaper.mp4", "Cool Wallpaper (2).mp4", … inside ~/Wallpapers
function wallpaperPath(title, ext) {
  const base = String(title || 'wallpaper').replace(/[\/\\:*?"<>|\x00-\x1f]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 100) || 'wallpaper';
  let f = path.join(P.WALLPAPERS, `${base}.${ext}`);
  for (let n = 2; fs.existsSync(f); n++) f = path.join(P.WALLPAPERS, `${base} (${n}).${ext}`);
  return f;
}

// One frame via the bundled mpv (its image output), 640 px wide.
function makeThumb(video, out) {
  const tmp = out + '.d';
  return new Promise(resolve => {
    fs.mkdirSync(tmp, { recursive: true });
    const args = ['--no-config', '--no-audio', '--frames=1', '--vo=image', '--vo-image-format=jpg', '--vf=scale=640:-2', `--vo-image-outdir=${tmp}`];
    if (VIDEO_EXT.test(video)) args.push('--start=10%');
    const p = spawn(path.join(P.BIN_DIR, 'mpv.exe'), [...args, video], { stdio: 'ignore', windowsHide: true });
    const done = ok => {
      let f = '';
      try { f = fs.readdirSync(tmp)[0]; if (ok && f) fs.renameSync(path.join(tmp, f), out); } catch {}
      fs.rmSync(tmp, { recursive: true, force: true });
      resolve(ok && !!f && fs.existsSync(out));
    };
    p.on('close', code => done(code === 0));
    p.on('error', () => done(false));
  });
}

async function importFile(src) {
  if (!FOLDER_EXT.test(src)) throw new Error('Unsupported file type (use mp4, webm, mkv, jpg, png or webp)');
  const ext = path.extname(src).slice(1).toLowerCase();
  const title = path.basename(src).replace(/\.[^.]+$/, '').replace(/[-_]+/g, ' ');
  // Already in ~/Wallpapers: nothing to copy, the folder scan shows it.
  if (path.dirname(path.resolve(src)) === P.WALLPAPERS) return null;
  const file = wallpaperPath(title, ext);
  await fs.promises.copyFile(src, file);
  const uid = `local:${Buffer.from(file).toString('base64url').slice(-24)}`;
  const d = path.join(P.LIBRARY, safeName(uid));
  fs.mkdirSync(d, { recursive: true });
  const meta = { uid, source: 'local', title, type: IMAGE_EXT.test(file) ? 'image' : 'video', file, owned: true, added: Date.now(), size: fs.statSync(file).size, tags: [] };
  if (meta.type === 'video') await makeThumb(file, path.join(d, 'thumb.jpg'));
  else await makeThumb(file, path.join(d, 'thumb.jpg'));
  fs.writeFileSync(path.join(d, 'meta.json'), JSON.stringify(meta, null, 2));
  return meta;
}

function inWallpapers(f) { return !!f && path.dirname(path.resolve(f)) === P.WALLPAPERS; }

function remove(item) {
  if (item.source === 'workshop' && /^ws:/.test(item.uid)) {
    // the downloaded workshop folder (the caller unsubscribes in Steam)
    const id = String(item.remoteId || item.uid.slice(3));
    if (/^\d+$/.test(id)) for (const d of P.workshopDirs()) {
      const dir = path.join(d, id);
      if (dir.startsWith(d + path.sep) && fs.existsSync(dir)) fs.rmSync(dir, { recursive: true, force: true });
    }
    return;
  }
  if (item.dir && path.resolve(item.dir).startsWith(path.join(P.DATA, 'fixed') + path.sep)) {
    fs.rmSync(item.dir, { recursive: true, force: true }); // Prism's patched copy of a scene
  }
  if (item.source === 'folder') {
    if (inWallpapers(item.file)) fs.rmSync(item.file, { force: true });
    return;
  }
  const d = path.join(P.LIBRARY, safeName(item.uid));
  if (d.startsWith(P.LIBRARY + path.sep) && fs.existsSync(d)) {
    const meta = readJSON(path.join(d, 'meta.json'));
    // Prism-owned files (downloads, imported copies) live in ~/Wallpapers or inside the item dir.
    if (meta && meta.owned && inWallpapers(meta.file)) fs.rmSync(meta.file, { force: true });
    fs.rmSync(d, { recursive: true, force: true });
    return meta;
  }
}

module.exports = { scan, scanWorkshop, scanLocal, scanFolder, importFile, remove, makeThumb, safeName, fileUrl, wallpaperPath, VIDEO_EXT, setThumbListener: fn => { onThumbs = fn; } };
