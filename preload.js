'use strict';
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('kb', {
  graphics: () => ipcRenderer.invoke('app:graphics'),
  onGraphics: (callback) => {
    const listener = (_event, status) => callback(status);
    ipcRenderer.on('app:graphics', listener);
    return () => ipcRenderer.removeListener('app:graphics', listener);
  },
  state: (full) => ipcRenderer.invoke('keys:state', full),
  apply: (settings) => ipcRenderer.invoke('keys:apply', settings),
  restore: () => ipcRenderer.invoke('keys:restore'),
});
