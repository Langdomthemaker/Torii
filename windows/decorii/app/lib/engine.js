// Decorii for Windows: the wallpaper itself is run by decorii-engine.exe (Rust, next to Decorii.exe).
// It plays videos with mpv inside the desktop's WorkerW (behind the icons), sets pictures as the normal
// Windows wallpaper, pauses for fullscreen games and starts itself at login. This file only tells it what to show.
//   video          -> mpv
//   image          -> Windows wallpaper
//   scene / web    -> their Workshop preview (animated GIF previews play as a video): Windows can't render scenes without Wallpaper Engine
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { fileURLToPath } = require('url');
const EventEmitter = require('events');
const P = require('./paths');

const STATE_FILE = path.join(P.CONFIG, 'state.json');
const ENGINE = path.join(P.BIN_DIR, 'decorii-engine.exe');

const DEFAULT_SETTINGS = { muted: true, volume: 40, fps: 30, pauseOnFullscreen: true, scaling: 'fill', quality: 'hd' };

const bus = new EventEmitter();
const BIN = { engine: fs.existsSync(ENGINE), mpv: fs.existsSync(path.join(P.BIN_DIR, 'mpv.exe')) };

function loadState() {
  let s = {};
  try { s = JSON.parse(fs.readFileSync(STATE_FILE, 'utf8')); } catch {}
  return { outputs: s.outputs || {}, settings: { ...DEFAULT_SETTINGS, ...(s.settings || {}) }, favorites: s.favorites || [], history: s.history || [], props: s.props || {} };
}
let state = loadState();
function reload() { state = loadState(); }
function saveState() {
  const tmp = STATE_FILE + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(state, null, 2));
  fs.renameSync(tmp, STATE_FILE);
  bus.emit('change', publicState());
}

// The real screens, laid out like Prism's Displays page. They all show the same wallpaper: it's one WorkerW window.
function monitors() {
  let ds = [];
  try { ds = require('electron').screen.getAllDisplays(); } catch {}
  if (!ds.length) return [{ name: 'Display 1', width: 1920, height: 1080, refresh: 60, scale: 1, x: 0, y: 0, desc: '', focused: true }];
  const primary = (() => { try { return require('electron').screen.getPrimaryDisplay().id; } catch { return ds[0].id; } })();
  return ds.map((d, i) => ({
    name: `Display ${i + 1}`, width: Math.round(d.size.width * d.scaleFactor), height: Math.round(d.size.height * d.scaleFactor),
    refresh: Math.round(d.displayFrequency || 60), scale: d.scaleFactor, x: d.bounds.x, y: d.bounds.y,
    desc: d.label || (d.id === primary ? 'Main display' : ''), focused: d.id === primary,
  }));
}

function rendererKind(item) {
  if (item.type === 'image') return 'image';
  if (item.file && item.type !== 'scene' && item.type !== 'web') return 'video';
  return 'preview';
}

// The file decorii-engine.exe should show for this item.
function target(item) {
  if (rendererKind(item) !== 'preview') return item.file;
  if (item.dir) {
    try {
      const pj = JSON.parse(fs.readFileSync(path.join(item.dir, 'project.json'), 'utf8').replace(/^﻿/, ''));
      if (pj.preview && fs.existsSync(path.join(item.dir, pj.preview))) return path.join(item.dir, pj.preview);
    } catch {}
  }
  if (item.thumb && item.thumb.startsWith('file:')) return fileURLToPath(item.thumb.split('?')[0]);
  return '';
}

function engine(args) {
  if (!BIN.engine) throw new Error('decorii-engine.exe is missing next to Decorii.exe');
  const p = spawn(ENGINE, args, { detached: true, stdio: 'ignore', windowsHide: true });
  p.on('error', () => {});
  p.unref();
}

// Same key=value file the engine reads (src/main.rs Settings).
function writeEngineSettings(file) {
  const s = state.settings;
  const text = `current=${file || ''}\nsound=${!s.muted}\ngame_mode=${!!s.pauseOnFullscreen}\nfill=${s.scaling === 'fill'}\n`;
  fs.writeFileSync(path.join(P.CONFIG, 'settings'), text);
}

function sync() {
  const it = Object.values(state.outputs)[0];
  const file = it ? target(it) : '';
  if (it && !file) throw new Error('Nothing Windows can show for this wallpaper');
  writeEngineSettings(file);
  engine(file ? ['--run'] : ['--stop']);
}

function snapshot(item) {
  const keep = ['uid', 'source', 'remoteId', 'title', 'type', 'dir', 'file', 'thumb', 'previewVideo', 'page', 'tags'];
  return Object.fromEntries(keep.filter(k => item[k] !== undefined).map(k => [k, item[k]]));
}

function apply(item) {
  const it = { ...snapshot(item), kind: rendererKind(item), pid: 0, since: Date.now() };
  state.outputs = Object.fromEntries(monitors().map(m => [m.name, it]));
  sync();
  state.history = [item.uid, ...state.history.filter(u => u !== item.uid)].slice(0, 50);
  saveState();
  return publicState();
}

function stop() {
  state.outputs = {};
  sync();
  saveState();
  return publicState();
}

function restore() {
  try { sync(); return []; } catch (e) { return [e.message]; }
}

function publicState() {
  const live = fs.existsSync(path.join(P.DATA, 'running.pids')); // the engine's own pidfile
  const outputs = {};
  for (const [o, v] of Object.entries(state.outputs)) outputs[o] = { ...v, running: v.kind !== 'video' || live };
  return { outputs, settings: state.settings, favorites: state.favorites, history: state.history, bins: BIN };
}

function setSettings(patch) {
  const before = state.settings;
  state.settings = { ...state.settings, ...patch };
  saveState();
  if (['muted', 'pauseOnFullscreen', 'scaling'].some(k => before[k] !== state.settings[k]) && Object.keys(state.outputs).length) restore();
  return publicState();
}

function toggleFavorite(uid) {
  state.favorites = state.favorites.includes(uid) ? state.favorites.filter(u => u !== uid) : [uid, ...state.favorites];
  saveState();
  return publicState();
}

const logTail = () => '';

module.exports = { bus, BIN, monitors, apply, stop, restore, rendererKind, publicState, setSettings, toggleFavorite, logTail, state: () => state, saveState, reload, target };
