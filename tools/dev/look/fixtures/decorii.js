// Decorii sample data for look.sh (shapes match apps/decorii/src/app.rs dispatch). Pictures: picsum.photos.
{
const pic = (seed, w = 640, h = 360) => `https://picsum.photos/seed/${seed}/${w}/${h}`;
const now = Date.now();
const lib = [
  { uid: 'dir:torii', source: 'folder', title: 'torii', type: 'image', file: '/usr/share/torii/branding/wallpaper.jpg', installed: true, size: 2.1e6, added: now, tags: [], thumb: `${LOOK_ROOT}/branding/wallpaper.jpg`, previewVideo: '' },
  ...['lake', 'city', 'forest', 'neon', 'snow', 'desert', 'night'].map((s, i) => ({
    uid: `dir:${s}`, source: 'folder', title: `${s} ${i % 2 ? 'loop' : 'view'}`, type: i % 2 ? 'video' : 'image', file: `/home/you/Wallpapers/${s}.jpg`,
    installed: true, size: (i + 2) * 3e6, added: now - i * 864e5, tags: [], thumb: pic(s), previewVideo: '' })),
  ...['mecha', 'koi', 'aurora'].map((s, i) => ({
    uid: `ws:${300 + i}`, source: 'workshop', remoteId: String(300 + i), title: `${s} wallpaper 4K`, type: i === 1 ? 'scene' : 'video', installed: true, dir: '', file: '',
    thumb: pic(s), previewVideo: '', page: '', tags: [], rating: 'Everyone', hasProps: false, added: now - 9e8 })),
];
const state = {
  outputs: { 'DP-1': { uid: 'dir:torii', title: 'torii', thumb: `${LOOK_ROOT}/branding/wallpaper.jpg`, kind: 'image', running: true } },
  settings: { muted: false, volume: 40, pauseOnFullscreen: true, scaling: 'fill', quality: 'hd', autoTheme: true, screens: 'same', soundOutput: '', pauseAnyFullscreen: false, pauseOnBattery: true, muteForGames: true, muteForFullscreen: false, rotateMinutes: 0 },
  we: 'missing',
  favorites: ['dir:lake'], history: [], accent: { bg: '#e8b4a0', fg: '#2b160d' },
  bins: { engine: true, mpv: true, swaybg: false, ffmpeg: true },
};
const monitors = [{ name: 'DP-1', width: 2560, height: 1440, refresh: 165, scale: 1, x: 0, y: 0, desc: 'Dell S2721DGF', focused: true }, { name: 'HDMI-A-1', width: 1920, height: 1080, refresh: 60, scale: 1, x: 2560, y: 180, desc: 'LG 24MP', focused: false }];
window.FIX = {
  init: { state, monitors, library: lib, sources: [{ id: 'workshop', name: 'Steam Workshop' }, { id: 'motionbgs', name: 'MotionBGs' }, { id: 'moewalls', name: 'MoeWalls' }] },
  library: lib, monitors, settings: p => (Object.assign(state.settings, p), state), retheme: () => state, favorite: () => state, apply: () => state, stop: () => state, favicons: {},
  browse: ({ source }) => ({ hasMore: true, items: ['ridge', 'tokyo', 'rain', 'sunset', 'space', 'ocean', 'cat', 'train', 'garden', 'storm', 'castle', 'bloom'].map((s, i) => ({
    uid: `${source}:${s}`, source, remoteId: s, title: `${s[0].toUpperCase()}${s.slice(1)} ${['live wallpaper', 'loop', '4K'][i % 3]}`, type: 'video', installed: i === 2,
    thumb: pic(s), remoteThumb: pic(s), previewVideo: '', page: '', tags: ['Anime', 'Nature', 'Game'].slice(0, 1 + i % 3), rating: 'Everyone', subs: 1200 * (i + 1) })) }),
  properties: { schema: {}, values: {}, description: '' },
};
}
