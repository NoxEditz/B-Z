'use strict';
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('kb', {
  state: (full) => ipcRenderer.invoke('keys:state', full),
  apply: (settings) => ipcRenderer.invoke('keys:apply', settings),
  restore: () => ipcRenderer.invoke('keys:restore'),
});
