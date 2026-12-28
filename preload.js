'use strict';
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('kb', {
  state: (full) => ipcRenderer.invoke('keys:state', full),
  apply: (settings) => ipcRenderer.invoke('keys:apply', settings),
  restore: () => ipcRenderer.invoke('keys:restore'),
});
contextBridge.exposeInMainWorld('ms', {
  state: () => ipcRenderer.invoke('mouse:state'),
  apply: (settings) => ipcRenderer.invoke('mouse:apply', settings),
  restore: () => ipcRenderer.invoke('mouse:restore'),
});
