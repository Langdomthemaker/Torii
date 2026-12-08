// Decorii for Windows: where things live. (Non-Windows only for off-screen UI tests.)
const os = require('os');
const path = require('path');
const fs = require('fs');

const WIN = process.platform === 'win32';
const HOME = os.homedir();
const APPDATA = process.env.APPDATA || path.join(HOME, '.config');
const LOCAL = process.env.LOCALAPPDATA || path.join(HOME, '.cache');
const CONFIG = path.join(APPDATA, 'decorii');             // decorii-engine.exe reads its settings here too
const DATA = path.join(LOCAL, 'decorii');
const CACHE = path.join(LOCAL, 'decorii', 'cache');
const LIBRARY = path.join(DATA, 'library');               // metadata + thumbs only
const WALLPAPERS = process.env.DECORII_WALLPAPERS || path.join(HOME, 'Pictures', 'Wallpapers');
const RUNTIME = CACHE;
// decorii-engine.exe and mpv.exe ship next to Decorii.exe
const BIN_DIR = path.dirname(process.execPath);
for (const d of [CONFIG, DATA, CACHE, LIBRARY, WALLPAPERS, path.join(CACHE, 'thumbs')]) fs.mkdirSync(d, { recursive: true });

function steamRoots() {
  const cands = WIN
    ? [path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Steam'), path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Steam')]
    : [path.join(HOME, '.local/share/Steam'), path.join(HOME, '.steam/steam')];
  const roots = new Set();
  for (const c of cands) {
    if (!fs.existsSync(path.join(c, 'steamapps'))) continue;
    roots.add(fs.realpathSync(c));
    // Extra library folders (Windows paths are written with escaped backslashes: "D:\\SteamLibrary")
    try {
      const vdf = fs.readFileSync(path.join(c, 'steamapps', 'libraryfolders.vdf'), 'utf8');
      for (const m of vdf.matchAll(/"path"\s+"([^"]+)"/g)) {
        const p = m[1].replace(/\\\\/g, '\\');
        if (fs.existsSync(path.join(p, 'steamapps'))) roots.add(fs.realpathSync(p));
      }
    } catch {}
  }
  return [...roots];
}

function workshopDirs() {
  return steamRoots().map(r => path.join(r, 'steamapps', 'workshop', 'content', '431960')).filter(d => fs.existsSync(d));
}

function weAssetsDir() { return ''; }

module.exports = { WIN, HOME, CONFIG, DATA, CACHE, LIBRARY, WALLPAPERS, RUNTIME, BIN_DIR, steamRoots, workshopDirs, weAssetsDir };
