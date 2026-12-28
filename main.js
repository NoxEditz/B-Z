'use strict';
const { app, BrowserWindow, ipcMain, Menu } = require('electron');
const path = require('node:path');
const { spawn } = require('node:child_process');
const readline = require('node:readline');

if (!app.requestSingleInstanceLock()) app.quit();

let win = null;
let helper = null;
let nextId = 1;
const waiting = new Map();

function helperPath() {
  return app.isPackaged ? path.join(process.resourcesPath, 'helper', 'hid.ps1') : path.join(__dirname, 'helper', 'hid.ps1');
}

function failAll(message) {
  for (const done of waiting.values()) done({ ok: false, error: message });
  waiting.clear();
}

function startHelper() {
  if (process.platform !== 'win32') return null;
  const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', helperPath()], { windowsHide: true });
  const gone = () => {
    if (helper === child) helper = null;
    failAll('The keyboard helper stopped.');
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

function ask(request) {
  helper = helper || startHelper();
  if (!helper) return Promise.resolve({ ok: false, error: 'KEYS talks to the keyboard on Windows only.' });
  const id = nextId++;
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      waiting.delete(id);
      resolve({ ok: false, error: 'The keyboard took too long to answer.' });
    }, 20000);
    waiting.set(id, (msg) => { clearTimeout(timer); resolve(msg); });
    helper.stdin.write(JSON.stringify({ ...request, id }) + '\n');
  });
}

ipcMain.handle('keys:state', (_e, full) => ask({ op: 'state', full: !!full }));
ipcMain.handle('keys:apply', (_e, s) => ask({
  op: 'apply', mode: s.mode, speed: s.speed, brightness: s.brightness, left: !!s.left, color: s.color,
}));
ipcMain.handle('keys:restore', () => ask({ op: 'restore' }));

app.whenReady().then(() => {
  Menu.setApplicationMenu(null);
  win = new BrowserWindow({
    width: 1280, height: 820, minWidth: 940, minHeight: 640,
    backgroundColor: '#07070c', title: 'KEYS', icon: path.join(__dirname, 'build', 'icon.png'),
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, sandbox: true },
  });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', (e) => e.preventDefault());
  win.loadFile(path.join(__dirname, 'renderer', 'index.html'));
});
app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.focus(); } });
app.on('window-all-closed', () => app.quit());
app.on('will-quit', () => { if (helper) helper.stdin.end(); });
