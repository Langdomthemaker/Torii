// Tunii sample data for look.sh (shapes match apps/tunii/src/main.rs dispatch).
{
const n = (value, min, max) => ({ kind: 'num', value, min, max });
const b = value => ({ kind: 'bool', value });
const LOOK = {
  gaps_in: n(5, 0, 20), gaps_out: n(20, 0, 40), border_size: n(2, 0, 6), rounding: n(10, 0, 24),
  active_opacity: n(1, 0.5, 1), inactive_opacity: n(0.92, 0.5, 1),
  blur: b(true), blur_size: n(6, 1, 16), blur_passes: n(3, 1, 4),
  shadow: b(true), dim_inactive: b(false), animations: b(true), vrr: n(2, 0, 2), hide_cursor: n(0, 0, 30),
  layout: 'dwindle', cursor_size: 24,
};
window.FIX = {
  accent: { bg: '#e8b4a0', fg: '#2b160d' },
  look: LOOK, preset: () => LOOK,
  displays: { night: null, displays: [
    { name: 'DP-1', label: 'Dell S2721DGF', current: '2560x1440@165', scale: 1, modes: [{ id: '2560x1440@165', label: '2560 × 1440, 165 Hz' }, { id: '2560x1440@60', label: '2560 × 1440, 60 Hz' }, { id: '1920x1080@144', label: '1920 × 1080, 144 Hz' }] },
    { name: 'eDP-1', label: 'Built-in screen', current: '1920x1080@144', scale: 1.25, modes: [{ id: '1920x1080@144', label: '1920 × 1080, 144 Hz' }, { id: '1920x1080@60', label: '1920 × 1080, 60 Hz' }] },
  ] },
  sound: { volume: 62, sinks: [{ id: '47', name: 'Headphones', default: true }, { id: '52', name: 'Dell S2721DGF (HDMI)', default: false }] },
  bluetooth: { present: true, on: true, devices: [{ name: 'Xbox Wireless Controller', mac: 'AA:BB', connected: true }, { name: 'WH-1000XM4', mac: 'CC:DD', connected: false }] },
  input: { sensitivity: 0, natural: false, accel: false, follow: true, repeatRate: 30, repeatDelay: 400, layout: 'us', layouts: [{ id: 'us', name: 'English (US)' }, { id: 'tr', name: 'Turkish' }, { id: 'de', name: 'German' }] },
  power: { mode: "balanced", modes: ["power-saver", "balanced"], brightness: 70 },
  idle: { dim: 2, lock: 5, off: 10, sleep: 30, lockOnSleep: true }, setIdle: p => p,
  startup: { on: ['discord'], apps: [{ id: 'discord', name: 'Discord' }, { id: 'steam', name: 'Steam' }, { id: 'nextcloud', name: 'Nextcloud' }] },
  defaults: { browser: 'firefox-esr.desktop', files: 'org.kde.dolphin.desktop', browsers: [{ id: 'firefox-esr.desktop', name: 'Firefox' }, { id: 'app.zen_browser.zen.desktop', name: 'Zen' }], fileManagers: [{ id: 'org.kde.dolphin.desktop', name: 'Dolphin' }] },
  shortcuts: [
    { keys: ['Super'], what: 'Open the launcher' }, { keys: ['Super', 'Enter'], what: 'Terminal' }, { keys: ['Super', 'Q'], what: 'Close the window' },
    { keys: ['Super', 'E'], what: 'Files' }, { keys: ['Super', 'F'], what: 'Fullscreen' }, { keys: ['Super', 'L'], what: 'Lock the screen' },
    { keys: ['Print'], what: 'Screenshot an area' }, { keys: ['Super', '1-9'], what: 'Go to workspace' },
  ],
};
}
