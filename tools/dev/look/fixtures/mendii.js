// Mendii sample data for look.sh (shapes match apps/mendii/src/main.rs dispatch).
{
const CHECKS = [
  { id: 'net', title: 'Internet', how: 'ping -c1 -W2 1.1.1.1\nresolvectl query debian.org' },
  { id: 'sound', title: 'Sound', how: 'wpctl status' },
  { id: 'disk', title: 'Disk space', how: 'df -h / /home' },
  { id: 'updates', title: 'Updates', how: 'apt list --upgradable' },
  { id: 'services', title: 'Services', how: 'systemctl --failed' },
  { id: 'bt', title: 'Bluetooth', how: 'bluetoothctl show' },
  { id: 'names', title: 'Website names (DNS)', how: 'getent ahosts deb.debian.org' },
  { id: 'clock', title: 'Clock', how: 'timedatectl show -p NTP -p NTPSynchronized' },
  { id: 'graphics', title: 'Graphics driver', how: 'torii-drivers --status' },
  { id: 'memory', title: 'Memory', how: 'cat /proc/swaps' },
  { id: 'battery', title: 'Battery', how: 'cat /sys/class/power_supply/BAT*/capacity' },
  { id: 'printer', title: 'Printers', how: 'lpstat -p' },
];
const RESULT = {
  net: { state: 'ok', summary: 'Connected. Websites answer in 14 ms.' },
  sound: { state: 'warn', summary: 'Sound plays through HDMI (the monitor), not the headphones.', fix: { label: 'Use the headphones', commands: 'wpctl set-default 47' } },
  disk: { state: 'ok', summary: '312 GB free of 476 GB' },
  updates: { state: 'warn', summary: '14 updates are waiting, 2 of them security fixes.', fix: { label: 'Update now', commands: 'pkexec apt-get -y full-upgrade' } },
  services: { state: 'bad', summary: 'The printer service (cups) keeps crashing.', fix: { label: 'Restart it', commands: 'pkexec systemctl restart cups' } },
  bt: { state: '', summary: 'Bluetooth is off' },
  names: { state: 'ok', summary: 'Websites are found by name' },
  clock: { state: 'ok', summary: 'Right on time' },
  graphics: { state: 'ok', summary: 'Working' },
  memory: { state: 'ok', summary: '9.4 GB free of 15.5 GB' },
  battery: { state: 'warn', summary: '81% charged. Worn: it holds 54% of what it did new; a new battery will last much longer.' },
  printer: { state: '', summary: 'No printers set up' },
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
  settings: { notify: true, autofix: true, every: '6h' },
  setSettings: p => Object.assign(FIX.settings, p),
  junk: [
    { id: 'journal', title: 'System logs', size: '1.2 GB', bytes: 1.2e9, why: 'Keeps the last 200 MB, enough to find any recent problem' },
    { id: 'thumbs', title: 'Picture previews', size: '184 MB', bytes: 1.84e8, why: 'Small copies of pictures the file manager made; it remakes them when needed' },
    { id: 'trash', title: 'Trash', size: '3.4 GB', bytes: 3.4e9, why: 'Files you deleted. Gone for good after this' },
    { id: 'crashes', title: 'Crash reports', size: '0 MB', bytes: 0, why: 'Memory dumps from programs that crashed' },
    { id: 'gamelogs', title: 'Game problem logs', size: '12 MB', bytes: 1.2e7, why: 'steam-*.log files from Gamii\'s Log problems option' },
  ],
  startup: { total: 'Startup finished in 4.1s (firmware) + 1.9s (loader) + 2.3s (kernel) + 6.8s (userspace) = 15.1s', slow: [
    { unit: 'NetworkManager-wait-online.service', secs: 5.9, skip: 'Waits for the network before finishing startup. Desktops don\'t need to wait.' },
    { unit: 'snapper-boot.service', secs: 1.4 }, { unit: 'systemd-udev-settle.service', secs: 1.1 }, { unit: 'plymouth-quit-wait.service', secs: 0.9 }, { unit: 'apparmor.service', secs: 0.4 } ],
    autostart: [{ file: 'blueman.desktop', name: 'Bluetooth tray', on: true }, { file: 'discord.desktop', name: 'Discord', on: true }, { file: 'steam.desktop', name: 'Steam', on: false }] },
};
}
