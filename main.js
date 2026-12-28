'use strict';
const { app, BrowserWindow, ipcMain, Menu } = require('electron');
const path = require('node:path');
const { spawn } = require('node:child_process');
const readline = require('node:readline');

let win = null;

// Ask Chromium to use GPU rasterization where the installed driver supports it.
// Hardware acceleration remains enabled by default; Chromium can fall back safely.
app.commandLine.appendSwitch('enable-gpu-rasterization');

let gpuInfoReady = false;
function graphicsStatus() {
  const features = gpuInfoReady ? app.getGPUFeatureStatus() : {};
  return {
    ready: gpuInfoReady,
    hardwareAcceleration: gpuInfoReady ? app.isHardwareAccelerationEnabled() : null,
    compositing: features.gpu_compositing || 'unknown',
    rasterization: features.rasterization || 'unknown',
  };
}
app.on('gpu-info-update', () => {
  gpuInfoReady = true;
  if (win && !win.isDestroyed()) win.webContents.send('app:graphics', graphicsStatus());
});

if (!app.requestSingleInstanceLock()) app.quit();


// The keyboard helper runs separately so a stalled HID call cannot freeze the UI.
function device(script, name) {
  let helper = null;
  let nextId = 1;
  const waiting = new Map();
  const file = () => app.isPackaged ? path.join(process.resourcesPath, 'helper', script) : path.join(__dirname, 'helper', script);
  function start() {
    if (process.platform !== 'win32') return null;
    const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', file()], { windowsHide: true });
    const gone = () => {
      if (helper === child) helper = null;
      for (const done of waiting.values()) done({ ok: false, error: `The ${name} helper stopped.` });
      waiting.clear();
    };
    child.on('error', gone);
    child.on('exit', gone);
    child.stdin.on('error', () => {});
    child.stderr.on('data', (d) => console.error(String(d)));
    readline.createInterface({ input: child.stdout }).on('line', (line) => {
      let msg;
      try { msg = JSON.parse(line); } catch { return; }
      const done = waiting.get(msg.id);
      if (done) { waiting.delete(msg.id); done(msg); }
    });
    return child;
  }
  return {
    ask(request) {
      helper = helper || start();
      if (!helper) return Promise.resolve({ ok: false, error: `KEYS talks to the ${name} on Windows only.` });
      const id = nextId++;
      return new Promise((resolve) => {
        const timer = setTimeout(() => {
          waiting.delete(id);
          resolve({ ok: false, error: `The ${name} took too long to answer.` });
        }, 30000);
        waiting.set(id, (msg) => { clearTimeout(timer); resolve(msg); });
        helper.stdin.write(JSON.stringify({ ...request, id }) + '\n');
      });
    },
    stop() { if (helper) helper.stdin.end(); },
  };
}

const keyboard = device('hid.ps1', 'keyboard');

ipcMain.handle('app:graphics', () => graphicsStatus());
ipcMain.handle('keys:state', (_e, full) => keyboard.ask({ op: 'state', full: !!full }));
ipcMain.handle('keys:apply', (_e, s) => keyboard.ask({
  op: 'apply', mode: s.mode, speed: s.speed, brightness: s.brightness, left: !!s.left, color: s.color,
}));
ipcMain.handle('keys:restore', () => keyboard.ask({ op: 'restore' }));

app.whenReady().then(() => {
  Menu.setApplicationMenu(null);
  win = new BrowserWindow({
    width: 1280, height: 820, minWidth: 940, minHeight: 640,
    backgroundColor: '#090a0f', title: 'KEYS · Lighting Studio', icon: path.join(__dirname, 'build', 'icon.png'),
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, sandbox: true },
  });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', (e) => e.preventDefault());
  win.loadFile(path.join(__dirname, 'renderer', 'index.html'));
});
app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.focus(); } });
app.on('window-all-closed', () => app.quit());
app.on('will-quit', () => keyboard.stop());
