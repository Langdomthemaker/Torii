// Portii sample data for look.sh (shapes match apps/portii/src/main.rs dispatch).
{
const games = [
  { id: '0100abcd12340000', name: 'Mountain Climb', built: true, uncap: false, size: '6.2 GB', hasSave: true, playing: false },
  { id: '0100beef00010000', name: 'Pixel Racer', built: true, uncap: true, size: '1.4 GB', hasSave: true, playing: false },
  { id: 'my-homebrew', name: 'my homebrew', built: false, uncap: false, size: '12 MB', hasSave: false, playing: false },
];
window.FIX = {
  accent: { bg: '#ff4f8b', fg: '#2b0d17' },
  state: { games, keys: { prod: true, title: false, found: '/home/you/.switch' }, missing: [], sinch: true },
  dumps: { folder: '/home/you/Games/Switch', exists: true, dumps: [
    { file: 'Mountain Climb [0100ABCD12340000][v0].nsp', update: 'Mountain Climb [0100ABCD12340800][v196608].nsp', name: 'Mountain Climb', size: '6.1 GB', added: true },
    { file: 'Tiny Farm [0100CAFE00020000].xci', name: 'Tiny Farm', size: '3.3 GB', added: false },
    { file: 'my_homebrew.nro', name: 'my homebrew', size: '12 MB', homebrew: true, added: false },
    { file: 'Old Thing [0100DEAD00030800].nsp', name: 'Old Thing', size: '', orphan: true },
  ] },
  progress: null, playing: null,
  streamState: { installed: true, running: false, ports: false, ufw: true, addresses: ['192.168.1.20'] },
  streamStart: { games: 2 }, streamSync: { games: 2 },
  keys: { prod: true, title: false, found: '/home/you/.switch' },
  settings: { folder: '/home/you/Games/Switch', uncapNew: false, docked: true, reports: true },
  setSettings: p => Object.assign(FIX.settings, p),
  saves: [{ id: '0100abcd12340000', name: 'Mountain Climb', size: '2 MB' }, { id: '0100beef00010000', name: 'Pixel Racer', size: '1 MB' }],
};
}
