'use strict';
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const { keys, width, height } = require('../renderer/layout');

assert.strictEqual(keys.length, 104, 'a full-size ANSI keyboard has 104 keys');
assert.strictEqual(new Set(keys.map((k) => k.code)).size, keys.length, 'key codes are unique');
for (const a of keys) {
  assert(a.x >= 0 && a.x + a.w <= width + 1e-9 && a.y >= 0 && a.y + a.h <= height + 1e-9, `${a.code} is inside the board`);
  for (const b of keys) {
    if (a !== b) assert(!(a.x < b.x + b.w - 1e-9 && b.x < a.x + a.w - 1e-9 && a.y < b.y + b.h - 1e-9 && b.y < a.y + a.h - 1e-9), `${a.code} overlaps ${b.code}`);
  }
}

const root = path.join(__dirname, '..');
const html = fs.readFileSync(path.join(root, 'renderer', 'index.html'), 'utf8');
const main = fs.readFileSync(path.join(root, 'main.js'), 'utf8');
const preload = fs.readFileSync(path.join(root, 'preload.js'), 'utf8');
const appSource = fs.readFileSync(path.join(root, 'renderer', 'app.js'), 'utf8');
const styles = fs.readFileSync(path.join(root, 'renderer', 'styles.css'), 'utf8');
assert(!html.includes('mouseView') && !html.includes('tabMouse') && !html.includes('mouse.js'), 'the UI is keyboard-only');
assert(!main.includes('mouse.ps1') && !main.includes('mouse:'), 'the main process exposes no mouse helper');
assert(!preload.includes("exposeInMainWorld('ms'"), 'the preload bridge exposes no mouse API');
assert(!fs.existsSync(path.join(root, 'renderer', 'mouse.js')), 'the mouse renderer module is removed');
assert(!fs.existsSync(path.join(root, 'helper', 'mouse.ps1')), 'the mouse HID helper is removed');

assert(html.includes('id="gpuStatus"'), 'the UI exposes GPU compositing status');
assert(main.includes("appendSwitch('enable-gpu-rasterization')"), 'GPU rasterization is requested where supported');
assert(main.includes("app.getGPUFeatureStatus()"), 'the app reads Chromium GPU status');
assert(!main.includes('isHardwareAccelerationEnabled'), 'startup does not call the unavailable Electron API');
assert(preload.includes("graphics: () => ipcRenderer.invoke('app:graphics')"), 'GPU status is exposed through preload');
assert(appSource.includes('const FRAME_INTERVAL = 1000 / 30'), 'the preview is capped at 30 FPS');
assert(appSource.includes('const shown = keys.map(() => [40, 42, 52, 0])'), 'preview colour state is initialised');
assert((appSource.match(/requestPreview\(\);/g) || []).length >= 4, 'settings and device state refresh the preview');
assert(appSource.includes('function shouldAnimate(now)'), 'static modes can stop the animation scheduler');
assert(!appSource.includes("stage.addEventListener('pointermove'"), 'the expensive pointer tilt interaction is removed');
assert(main.indexOf('let win = null;') >= 0 && main.indexOf('let win = null;') < main.indexOf("app.on('gpu-info-update'"), 'GPU event handler has a safely initialised window reference');
assert(appSource.includes("document.addEventListener('visibilitychange'"), 'animation pauses when the window is hidden');
assert(!html.includes('id="spill"') && !styles.includes('#spill'), 'the blurred spill canvas is removed');
console.log('ok');
