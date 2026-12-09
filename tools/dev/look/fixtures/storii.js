// Storii sample data for look.sh (shapes match apps/storii/src/main.rs dispatch). Icons: Flathub's CDN.
{
const fh = id => `https://dl.flathub.org/media/${id}`;
const ic = (id, path) => `https://dl.flathub.org/repo/appstream/x86_64/icons/128x128/${id}.png`;
const A = (id, name, source, summary) => ({ id, name, source, summary, icon: ic(id) });
const APPS = [
  A('org.gimp.GIMP', 'GIMP', 'Flathub', 'Create images and edit photographs'),
  A('com.obsproject.Studio', 'OBS Studio', 'Flathub', 'Live stream and record videos'),
  A('com.discordapp.Discord', 'Discord', 'Flathub', 'Messaging, voice and video'),
  A('org.kde.krita', 'Krita', 'Flathub', 'Digital painting'),
  A('com.spotify.Client', 'Spotify', 'Flathub', 'Music for everyone'),
  A('org.videolan.VLC', 'VLC', 'Flathub', 'Plays every video'),
  A('org.blender.Blender', 'Blender', 'Flathub', '3D modelling, animation, rendering'),
  A('com.heroicgameslauncher.hgl', 'Heroic', 'Flathub', 'Epic, GOG and Amazon games'),
  A('net.lutris.Lutris', 'Lutris', 'Flathub', 'All your games in one place'),
  A('org.libreoffice.LibreOffice', 'LibreOffice', 'Flathub', 'Documents, sheets, slides'),
];
window.FIX = {
  accent: { bg: '#e8b4a0', fg: '#2b160d' },
  home: {
    catalogs: { debian: true, flathub: true },
    featured: [
      { ...APPS[1], kicker: 'Editor\'s pick', screenshot: 'https://obsproject.com/assets/images/new_ui_dark.png' },
      { ...APPS[0], kicker: 'Make something', screenshot: null },
    ],
    shelves: [
      { title: 'Popular', sub: 'What people get first', apps: APPS.slice(0, 6) },
      { title: 'Games', sub: 'Launchers and tools', apps: [APPS[7], APPS[8]] },
      { title: 'Create', sub: 'Draw, edit, build', apps: [APPS[0], APPS[3], APPS[6]] },
    ],
  },
  search: q => APPS.filter(a => (a.name + a.summary).toLowerCase().includes(q.toLowerCase())),
  details: id => ({ ...(APPS.find(a => a.id === id || a.name.toLowerCase() === String(id).toLowerCase()) || APPS[0]), developer: 'The GIMP Team', license: 'GPL-3.0-or-later', homepage: 'https://www.gimp.org', installed: false, screenshot: null,
    description: 'GIMP is a free and open-source image editor. It does photo retouching, image composition and image authoring, and works with layers, masks, filters and plug-ins.' }),
  installed: [
    { name: 'Firefox', source: 'Debian', summary: 'Web browser', icon: null },
    { name: 'Steam', source: 'Debian', summary: 'Games', icon: null },
    { ...APPS[2] },
  ],
  updates: { debian: [{ name: 'linux-image-amd64', source: 'Debian', version: '6.12.48-1' }, { name: 'firefox-esr', source: 'Debian', version: '128.6.0esr-1' }], flathub: [{ name: 'Discord', source: 'Flathub', version: '0.0.78' }] },
  refresh: true,
};
}
