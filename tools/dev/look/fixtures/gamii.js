// Gamii sample data for look.sh (shapes match apps/gamii/src/main.rs dispatch).
{
const art = id => `https://cdn.cloudflare.steamstatic.com/steam/apps/${id}/header.jpg`;
const OPTS = [
  { id: 'gamemode', label: 'GameMode', why: 'Puts the CPU in its fastest mode while the game runs', on: true, v: 'gamemoderun' },
  { id: 'nvapi', label: 'NVIDIA DLSS and Reflex', why: 'Lets games use DLSS and Reflex through Proton', on: true, v: 'PROTON_ENABLE_NVAPI=1' },
  { id: 'ntsync', label: 'Faster Windows sync (NTSYNC)', why: 'Smoother frame times in many Windows games (Proton 10 or newer)', on: true, v: 'PROTON_USE_NTSYNC=1' },
  { id: 'mangohud', label: 'FPS overlay', why: 'Shows frame rate, CPU and GPU load in a corner (Shift+F12 hides it)', on: false, v: 'mangohud' },
];
window.FIX = {
  accent: { bg: '#e8b4a0', fg: '#2b160d' },
  games: {
    steam: true, recipes: [],
    games: [
      { appid: '2767030', name: 'Marvel Rivals', size: '68 GB', proton: 'Proton Experimental', art: art(2767030), log: ['err: EAC: game is not allowed to run under Proton (anti-cheat service not ready)', 'err: vkd3d: device lost'] },
      { appid: '1808500', name: 'ARC Raiders', size: '54 GB', proton: 'Proton 10.0', art: art(1808500), log: [] },
      { appid: '291550', name: 'Brawlhalla', size: '1.6 GB', proton: 'Proton 9.0', art: art(291550), log: [] },
      { appid: '730', name: 'Counter-Strike 2', size: '33 GB', proton: 'Linux native', art: art(730), log: [] },
      { appid: '367520', name: 'Hollow Knight', size: '9.1 GB', proton: 'Linux native', art: art(367520), log: [] },
      { appid: '1145360', name: 'Hades', size: '15 GB', proton: 'Proton 9.0', art: null, log: [] },
    ],
  },
  tweakInfo: () => ({ options: OPTS, extra: '-novid', current: 'gamemoderun %command%', steamRunning: true }),
  compose: ({ picked, extra }) => {
    const on = OPTS.filter(o => picked.includes(o.id));
    const env = on.filter(o => o.v.includes('=')).map(o => o.v), wrap = on.filter(o => !o.v.includes('=')).map(o => o.v);
    return [...env, ...wrap, '%command%', extra].filter(Boolean).join(' ');
  },
  tasks: {
    cpu: 23, cpuTemp: 61.4, memUsed: 9.8e9, memTotal: 16.7e9, swapUsed: 0.4e9,
    gpu: { busy: 47, vramUsed: 3.1e9, vramTotal: 8.6e9, temp: 58 },
    apps: [
      { name: 'Marvel Rivals', cpu: 18.2, mem: 6.1e9, keep: false, pid: 4121 },
      { name: 'Steam', cpu: 2.1, mem: 812e6, keep: false, pid: 2210 },
      { name: 'Firefox', cpu: 1.4, mem: 1.3e9, keep: false, pid: 1990 },
      { name: 'Discord', cpu: 0.8, mem: 540e6, keep: false, pid: 2401 },
      { name: 'Hyprland', cpu: 0.6, mem: 180e6, keep: true, pid: 980 },
      { name: 'Sound (PipeWire)', cpu: 0.3, mem: 41e6, keep: true, pid: 1012 },
    ],
  },
  tweaks: [
    { id: 'mapcount', title: 'Memory map limit', ok: true, summary: 'Set high enough for big games like Star Citizen and Hogwarts Legacy' },
    { id: 'power', title: 'Power mode', ok: false, summary: 'Balanced right now. Performance keeps the CPU at full speed for games.', fix: 'Use Performance' },
    { id: 'wallpaper', title: 'Live wallpaper pauses for games', ok: true, summary: 'Decorii stops the video wallpaper while a game is fullscreen' },
    { id: 'splitlock', title: 'Split-lock slowdown', ok: false, summary: 'On: the kernel slows down some games on purpose when they use an old CPU trick (Elden Ring, older Unity games)', fix: 'Turn it off' },
    { id: 'controllers', title: 'Controllers in Steam', ok: true, summary: 'PlayStation, Xbox, Switch and Steam controllers work in Steam Input' },
    { id: 'tearing', title: 'Fullscreen games skip the compositor', ok: true, summary: 'On: fullscreen games draw straight to the screen, lowest input lag' },
    { id: 'ntsync', title: 'NTSYNC', ok: true, summary: 'The kernel has it, so Proton 10 games can use it' },
  ],
  applySystemTweak: () => FIX.tweaks.map(t => ({ ...t, ok: true, fix: undefined })),
  hud: { installed: true, settings: { position: 'top-left', fps: true, frametime: true, cpu_stats: true, cpu_temp: true, gpu_stats: true, gpu_temp: false, ram: false, vram: true, fps_limit: 0, font_size: 20, horizontal: false, background_alpha: '0.4', toggle_hud: 'Shift_R+F12' } },
  setHud: p => (Object.assign(FIX.hud.settings, p), FIX.hud),
  protons: [{ name: 'Proton 9.0 (Beta)', custom: false }, { name: 'Proton - Experimental', custom: false }, { name: 'Proton Hotfix', custom: false }, { name: 'GE-Proton10-25', custom: true, games: 2 }, { name: 'GE-Proton9-27', custom: true, games: 0 }],
  geLatest: 'GE-Proton11-17',
  setup: [
    { title: 'Graphics driver', state: 'ok', summary: 'NVIDIA driver running' },
    { title: '32-bit games', state: 'ok', summary: '32-bit libraries installed, older games work' },
    { title: 'GameMode', state: 'ok', summary: 'Installed; Gamii adds it to games you tweak' },
    { title: 'FPS overlay', state: '', summary: 'MangoHud isn\'t installed. Get it from Storii if you want an FPS counter.' },
    { title: 'Steam', state: 'warn', summary: 'Installed but never opened. Log in once so your games show up.' },
  ],
};
}
