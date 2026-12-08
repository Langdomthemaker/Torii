const { contextBridge, ipcRenderer } = require('electron');
const CH = ['init', 'library', 'monitors', 'browse', 'apply', 'stop', 'restore', 'settings', 'favorite', 'download', 'cancel',
  'remove', 'importFiles', 'openExternal', 'openSteam', 'showFolder', 'properties', 'setProperties', 'log', 'win'];
const api = {};
for (const c of CH) api[c] = (...a) => ipcRenderer.invoke(c, ...a);
api.on = (ch, fn) => ipcRenderer.on(ch, (_, d) => fn(d));
contextBridge.exposeInMainWorld('prism', api);
