// Mendii sample data for look.sh (shapes match apps/mendii/src/main.rs dispatch).
{
const CHECKS = [
  { id: 'net', title: 'Internet', how: 'ping -c1 -W2 1.1.1.1\nresolvectl query debian.org' },
  { id: 'sound', title: 'Sound', how: 'wpctl status' },
  { id: 'disk', title: 'Disk space', how: 'df -h / /home' },
  { id: 'updates', title: 'Updates', how: 'apt list --upgradable' },
  { id: 'services', title: 'Services', how: 'systemctl --failed' },
  { id: 'bt', title: 'Bluetooth', how: 'bluetoothctl show' },
];
const RESULT = {
  net: { state: 'ok', summary: 'Connected. Websites answer in 14 ms.' },
  sound: { state: 'warn', summary: 'Sound plays through HDMI (the monitor), not the headphones.', fix: { label: 'Use the headphones', commands: 'wpctl set-default 47' } },
  disk: { state: 'ok', summary: '312 GB free of 476 GB' },
  updates: { state: 'warn', summary: '14 updates are waiting, 2 of them security fixes.', fix: { label: 'Update now', commands: 'pkexec apt-get -y full-upgrade' } },
  services: { state: 'bad', summary: 'The printer service (cups) keeps crashing.', fix: { label: 'Restart it', commands: 'pkexec systemctl restart cups' } },
  bt: { state: '', summary: 'Bluetooth is off' },
};
window.FIX = {
  accent: { bg: '#e8b4a0', fg: '#2b160d' },
  checks: CHECKS,
  check: id => ({ id, ...RESULT[id] }),
  fix: id => ({ id, state: 'ok', summary: 'Fixed', said: 'done' }),
  diagnose: text => ({ matched: true, tips: ['Headphones on a jack: plug them in fully, then pick them under Play sound through in Tunii > Sound.'], results: [{ ...CHECKS[1], ...RESULT.sound }] }),
  errors: [
    { who: 'cupsd', count: 12, last: 'Unable to open listen socket for address [v1.::1]:631 - Cannot assign requested address.' },
    { who: 'kernel', count: 3, last: 'nvidia-modeset: WARNING: GPU:0: Unable to read EDID for display device DP-2' },
    { who: 'steam', count: 2, last: 'src/steamexe/updateui_xpm.cpp (397) : Assertion Failed: m_pszLastStatus' },
  ],
  snapshots: [
    { n: 41, headline: 'Before installing GIMP', date: new Date(Date.now() - 2 * 3600e3).toISOString().slice(0, 19).replace('T', ' '), details: ['1 app added'], bootable: true },
    { n: 38, headline: 'Before the update', date: new Date(Date.now() - 26 * 3600e3).toISOString().slice(0, 19).replace('T', ' '), details: ['112 packages', 'new kernel 6.12.48'], bootable: true },
    { n: 30, headline: 'Torii as installed', date: '2026-12-01 18:04:00', details: [], bootable: false },
  ],
  watch: { on: true, last: { left: [] } },
  setWatch: on => on,
};
}
