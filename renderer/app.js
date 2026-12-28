'use strict';
const UNIT = 41;
const EFFECTS = [
  ['Off', 'All lights off.', ''],
  ['Colour cycle', 'The whole keyboard fades from one colour to the next.', 's'],
  ['Breathing', 'The light slowly fades in and out.', 'sc'],
  ['Static', 'One steady colour.', 'c'],
  ['Ripples', 'Rings spread from the key you press. Showed nothing on the tested keyboard.', 'sc'],
  ['Reaction', 'Keys you press light up, then fade.', 'sc'],
  ['Flash away', 'Light spreads from the key you press. Showed nothing on the tested keyboard.', 'sc'],
  ['Sine wave', 'Light ripples across the keyboard.', 'sc'],
  ['Raindrops', 'Keys light up at random, like drops.', 'sc'],
  ['Rainbow wave', 'A rainbow flows across the keyboard.', 'sd'],
  ['Rainbow wheel', 'A rainbow spins around the centre.', 'sd'],
  ['Adorn', 'A moving colour pattern.', 's'],
  ['Stars', 'Keys twinkle at random.', 'sc'],
  ['Shadow', 'Keys you press go dark, then come back.', 'sc'],
  ['Snake', 'A snake travels over the keys.', 'sc'],
];
const $ = (id) => document.getElementById(id);
const { keys, width, height } = LAYOUT;

// ui = what is being edited, device = what the keyboard reports
const ui = { mode: 3, speed: 2, brightness: 4, left: false, color: '#ff8800', random: false, colorTouched: false };
let device = null;
let dirty = false;
let busy = false;

/* ---------- colour helpers ---------- */
const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const hex = (c) => '#' + c.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');
// The green LEDs are much stronger than the red ones, so green is reduced on the way out.
const green = (h, power) => { const [r, g, b] = rgb(h); return hex([r, 255 * (g / 255) ** power, b]); };
function hsv(h, s = 1, v = 1) {
  const f = (n) => { const k = (n + h / 60) % 6; return 255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1))); };
  return [f(5), f(3), f(1)];
}
function hueOf(h) {
  const [r, g, b] = rgb(h);
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  if (!d) return 0;
  const sector = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return Math.round(sector * 60) % 360;
}
const noise = (a, b) => { const x = Math.sin(a * 91.7 + b * 47.3) * 43758.5453; return x - Math.floor(x); };

/* ---------- keyboard drawing ---------- */
const deck = $('deck');
deck.style.width = `${width * UNIT}px`;
deck.style.height = `${height * UNIT}px`;
const presses = [];
const nodes = keys.map((k, i) => {
  const el = document.createElement('button');
  el.type = 'button';
  el.className = 'key';
  el.tabIndex = -1;
  el.setAttribute('aria-label', k.code);
  Object.assign(el.style, { left: `${k.x * UNIT}px`, top: `${k.y * UNIT}px`, width: `${k.w * UNIT - 3}px`, height: `${k.h * UNIT - 3}px` });
  const cap = document.createElement('span');
  cap.textContent = k.label;
  el.append(cap);
  el.addEventListener('pointerdown', () => press(i));
  el.addEventListener('pointerup', () => el.classList.remove('down'));
  el.addEventListener('pointerleave', () => el.classList.remove('down'));
  deck.append(el);
  return el;
});
const byCode = new Map(keys.map((k, i) => [k.code, i]));
// The snake walks row by row, turning at each end
const snake = [...keys.keys()].sort((a, b) => keys[a].y - keys[b].y || (Math.round(keys[a].y) % 2 ? keys[b].x - keys[a].x : keys[a].x - keys[b].x));
const snakeAt = new Array(keys.length);
snake.forEach((key, n) => { snakeAt[key] = n; });

const centers = keys.map((k) => ({ x: k.x + k.w / 2, y: k.y + k.h / 2 }));
const fx = keys.map((k, i) => ({
  x: k.x + k.w / 2,
  y: k.y + k.h / 2,
  angle: Math.atan2(k.y + k.h / 2 - 3.2, k.x + k.w / 2 - 8) * 57.3,
  hue: noise(i, 1) * 360,
  drop: noise(i, 2),
  star: noise(i, 3) * 40,
}));
const TIME_MODES = new Set([1, 2, 7, 8, 9, 10, 11, 12, 14]);
const REACTIVE_MODES = new Set([4, 5, 6, 13]);
const FRAME_INTERVAL = 1000 / 30;
let frameTimer = null;
let frameRequest = null;
let lastFrameAt = 0;
let settleUntil = 0;

function scheduleFrame() {
  if (document.hidden || frameTimer !== null || frameRequest !== null) return;
  const delay = Math.max(0, FRAME_INTERVAL - (performance.now() - lastFrameAt));
  frameTimer = setTimeout(() => {
    frameTimer = null;
    frameRequest = requestAnimationFrame(frame);
  }, delay);
}
function requestPreview() {
  settleUntil = Math.max(settleUntil, performance.now() + 260);
  scheduleFrame();
}
function press(i) {
  nodes[i].classList.add('down');
  presses.push({ i, at: performance.now() / 1000 });
  if (presses.length > 18) presses.shift();
  requestPreview();
}
function hasRecentPress(now) {
  return presses.length > 0 && now - presses[presses.length - 1].at < 1.75;
}
function shouldAnimate(now) {
  if (!calm && TIME_MODES.has(ui.mode)) return true;
  return !calm && REACTIVE_MODES.has(ui.mode) && hasRecentPress(now);
}

// Only keys typed while this window has focus are seen, and nothing is stored or sent.
addEventListener('keydown', (e) => {
  if (e.target.closest('input, #dock button, header button')) return;
  const i = byCode.get(e.code);
  if (i !== undefined) { e.preventDefault(); if (!e.repeat) press(i); }
});
addEventListener('keyup', (e) => {
  const i = byCode.get(e.code);
  if (i !== undefined) nodes[i].classList.remove('down');
});

// Returns [r, g, b, level] for one key. Geometry and random seeds are precomputed.
function paint(i, t, now, base) {
  const k = fx[i];
  const dir = ui.left ? 1 : -1;
  const any = ui.random ? hsv((k.hue + t * 25) % 360) : base;
  let since = 9;
  let rings = 0;

  if (REACTIVE_MODES.has(ui.mode)) {
    for (let n = 0; n < presses.length; n++) {
      const p = presses[n];
      const age = now - p.at;
      if (age > 1.6) continue;
      if ((ui.mode === 5 || ui.mode === 13) && p.i === i) since = Math.min(since, age);
      if (ui.mode === 4 || ui.mode === 6) {
        const origin = centers[p.i];
        const distance = Math.hypot(k.x - origin.x, k.y - origin.y);
        const width_ = ui.mode === 4 ? 1 : 3;
        rings = Math.max(rings, Math.max(0, 1 - Math.abs(distance - age * 9) / width_) * Math.max(0, 1 - age / 1.6));
      }
    }
  }

  switch (ui.mode) {
    case 0: return [0, 0, 0, 0];
    case 1: return [...hsv((t * 45) % 360), 1];
    case 2: return [...(ui.random ? hsv(Math.floor(t / 3.14) * 67 % 360) : base), Math.abs(Math.sin(t))];
    case 3: return [...base, 1];
    case 4: return [...any, rings];
    case 5: return [...any, Math.max(0, 1 - since / .9)];
    case 6: return [...any, rings];
    case 7: return [...any, Math.max(0, 1 - Math.abs(k.y - 3.2 - Math.sin(k.x * .55 - t * 3) * 2.6) / 1.4)];
    case 8: {
      const step = Math.floor(t * .8 + k.drop * 3);
      const phase = (t * .8 + k.drop * 3) % 3;
      return [...any, noise(i, step) > .35 && phase % 1 < .6 ? 1 - (phase % 1) / .6 : 0];
    }
    case 9: return [...hsv((((k.x * 16 + dir * t * 110) % 360) + 360) % 360), 1];
    case 10: return [...hsv((((k.angle + dir * t * 110) % 360) + 360) % 360), 1];
    case 11: return [...hsv((Math.floor((k.x + k.y * 2 + t * 4) / 3) * 60) % 360), 1];
    case 12: return [...any, Math.max(0, Math.sin(t * 2 + k.star)) ** 8];
    case 13: return [...any, Math.min(1, since / 1.2)];
    case 14: {
      const d = (Math.floor(t * 14) - snakeAt[i] + keys.length) % keys.length;
      return [...any, d < 9 ? 1 - d / 10 : 0];
    }
    default: return [0, 0, 0, 0];
  }
}

const shown = keys.map(() => [40, 42, 52, 0]);
let clock = 0;
let last = performance.now() / 1000;
let from = null;
let switchedAt = 0;
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;

function sweep() {
  if (calm) return;
  from = shown.map((c) => c.slice());
  switchedAt = performance.now() / 1000;
}

function frame() {
  frameRequest = null;
  if (document.hidden) return;

  const nowMs = performance.now();
  const now = nowMs / 1000;
  const dt = Math.min(.1, Math.max(0, now - last));
  clock += dt * (.3 + ui.speed * .4);
  last = now;
  lastFrameAt = nowMs;

  // Expire reactive presses once their visual tail has faded.
  while (presses.length && now - presses[0].at > 1.8) presses.shift();

  const ease = calm ? 1 : 1 - Math.exp(-dt * 22);
  const base = rgb(ui.color);
  const dim = .36 + ui.brightness * .16;

  keys.forEach((k, i) => {
    const result = paint(i, clock, now, base);
    const a = Math.max(0, Math.min(1, result[3] * dim));
    let target = a < .02 ? [92, 95, 110, 0] : [result[0], result[1], result[2], a];

    if (from) {
      const progress = Math.max(0, Math.min(1, (now - switchedAt) * 2.6 - k.x / width));
      target = target.map((v, n) => from[i][n] + (v - from[i][n]) * progress);
    }

    const current = shown[i];
    for (let n = 0; n < 4; n++) current[n] += (target[n] - current[n]) * ease;

    const color = (current[0] | 0) + ' ' + (current[1] | 0) + ' ' + (current[2] | 0);
    const alpha = current[3].toFixed(2);
    const value = color + '/' + alpha;
    const el = nodes[i];
    if (el.dataset.v !== value) {
      el.dataset.v = value;
      el.style.setProperty('--c', color);
      el.style.setProperty('--a', alpha);
    }
  });

  if (from && now - switchedAt > 1) from = null;
  if (shouldAnimate(now) || from || nowMs < settleUntil) scheduleFrame();
}

document.addEventListener('visibilitychange', () => {
  if (document.hidden) {
    if (frameTimer !== null) clearTimeout(frameTimer);
    if (frameRequest !== null) cancelAnimationFrame(frameRequest);
    frameTimer = null;
    frameRequest = null;
  } else {
    last = performance.now() / 1000;
    requestPreview();
  }
});
/* ---------- controls ---------- */
const tabs = EFFECTS.map(([name], mode) => {
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = name;
  b.addEventListener('click', () => { sweep(); load(mode, false); changed(); });
  $('effects').append(b);
  return b;
});

function render() {
  const [name, about, flags] = EFFECTS[ui.mode];
  if ($('name').textContent !== name) {
    for (const id of ['name', 'about']) { $(id).classList.remove('swap'); void $(id).offsetWidth; $(id).classList.add('swap'); }
  }
  $('name').textContent = name;
  $('about').textContent = about;
  $('speed').value = ui.speed;
  $('speed').disabled = !flags.includes('s');
  $('brightness').value = ui.brightness;
  $('brightness').disabled = ui.mode === 0;
  $('left').checked = ui.left;
  $('leftRow').classList.toggle('off', !flags.includes('d'));
  $('colorPanel').classList.toggle('off', !flags.includes('c'));
  $('random').classList.toggle('sel', ui.random);
  $('random').disabled = ui.mode === 3;
  $('picker').value = ui.color;
  $('hue').value = hueOf(ui.color);
  $('hint').textContent = dirty ? 'Previewing. Press Apply to send this to your keyboard.' : 'Preview is an approximation. Type or click keys to try the reactive effects.';
  $('apply').classList.toggle('dirty', dirty);
  for (const id of ['speed', 'brightness']) $(id).style.setProperty('--fill', `${$(id).value * 25}%`);
  [...$('swatches').children].forEach((b) => b.classList.toggle('sel', !ui.random && b.dataset.color === ui.color));
  if (document.activeElement !== $('hex')) $('hex').value = ui.color.toUpperCase();
  const accent = flags.includes('c') && !ui.random ? ui.color : '#7c5cff';
  document.documentElement.style.setProperty('--accent', accent);
  tabs.forEach((b, i) => {
    b.classList.toggle('sel', i === ui.mode);
    b.classList.toggle('live', !!device && !device.custom && i === device.mode);
  });
  movePill();
}
// The highlight slides to the selected effect
function movePill() {
  const b = tabs[ui.mode];
  Object.assign($('pill').style, { width: `${b.offsetWidth}px`, height: `${b.offsetHeight}px`, transform: `translate(${b.offsetLeft}px, ${b.offsetTop}px)` });
}
new ResizeObserver(movePill).observe($('effects'));

// Fill the controls with what the keyboard has stored for an effect
function load(mode, fromDevice) {
  ui.mode = mode;
  ui.colorTouched = false;
  ui.random = false;
  const s = device && device.modes[mode];
  if (s) {
    ui.speed = s.speed;
    ui.brightness = fromDevice ? s.brightness : ui.brightness;
    ui.left = s.left;
    ui.random = s.random;
    if (s.color) ui.color = $('match').checked ? green(s.color, 1 / 3) : s.color.toLowerCase();
  }
  render();
  requestPreview();
}

let timer;
function changed() {
  dirty = true;
  render();
  requestPreview();
  clearTimeout(timer);
  if ($('live').checked) timer = setTimeout(apply, 450);
}
const setColor = (value) => { ui.color = value.toLowerCase(); ui.random = false; ui.colorTouched = true; changed(); };

$('speed').addEventListener('input', (e) => { ui.speed = +e.target.value; changed(); });
$('brightness').addEventListener('input', (e) => { ui.brightness = +e.target.value; changed(); });
$('left').addEventListener('change', (e) => { ui.left = e.target.checked; changed(); });
$('picker').addEventListener('input', (e) => setColor(e.target.value));
$('hue').addEventListener('input', (e) => setColor(hex(hsv(+e.target.value))));
$('hex').addEventListener('input', (e) => { const v = e.target.value.replace(/^#?/, '#'); if (/^#[0-9a-f]{6}$/i.test(v)) setColor(v); });
$('random').addEventListener('click', () => { ui.random = !ui.random; ui.colorTouched = true; changed(); });
for (const c of ['#ff0000', '#ff8800', '#ffff00', '#00ff00', '#00ffff', '#0000ff', '#ff00ff', '#ffffff']) {
  const b = document.createElement('button');
  b.type = 'button';
  b.style.background = c;
  b.dataset.color = c;
  b.setAttribute('aria-label', `Colour ${c}`);
  b.addEventListener('click', () => setColor(c));
  $('swatches').append(b);
}

/* ---------- keyboard link ---------- */
const status = (text) => { $('status').textContent = text; };

function connected(res, polled) {
  $('link').classList.toggle('on', res.ok);
  $('linkText').textContent = res.ok ? 'Keyboard connected' : 'Not connected';
  if (!res.ok) { device = null; $('nowName').textContent = res.error; render(); return; }
  const before = device ? JSON.stringify([device.mode, device.custom, device.modes[device.mode]]) : null;
  device = res.state;
  const s = device.modes[device.mode];
  $('nowName').textContent = device.custom ? `Custom profile ${device.profile}`
    : device.mode === 0 ? 'Off' : `${EFFECTS[device.mode][0]} · speed ${s.speed} · brightness ${s.brightness}`;
  // Follow Fn-key changes unless there are edits that have not been applied
  const after = JSON.stringify([device.mode, device.custom, s]);
  // A change seen while polling came from the Fn keys, so it replaces any preview
  if (!device.custom && (before === null ? !dirty : polled && before !== after)) {
    dirty = false;
    if (ui.mode !== device.mode) sweep();
    load(device.mode, true);
  } else render();
}

async function run(action, done, polled) {
  if (busy) return false;
  busy = true;
  try {
    const res = await action();
    connected(res, polled);
    if (done) status(res.ok ? done : res.error);
    return res.ok;
  } finally {
    busy = false;
  }
}

async function apply() {
  if (busy) { timer = setTimeout(apply, 300); return; }
  const flags = EFFECTS[ui.mode][2];
  let color = null;
  if (flags.includes('c') && ui.colorTouched) color = ui.random ? 'random' : ($('match').checked ? green(ui.color, 3) : ui.color);
  const sent = JSON.stringify(ui);
  status('Sending…');
  const ok = await run(() => window.kb.apply({ mode: ui.mode, speed: ui.speed, brightness: ui.brightness, left: ui.left, color }), 'Applied and confirmed by the keyboard.');
  if (ok && sent === JSON.stringify(ui)) { dirty = false; render(); }
}
$('apply').addEventListener('click', apply);
$('restore').addEventListener('click', async () => {
  if (busy) return;
  clearTimeout(timer);
  dirty = false;
  if (await run(() => window.kb.restore(), 'Original settings restored.')) load(device.custom ? 3 : device.mode, true);
});

let ticks = 0;
async function poll() {
  // Every few polls also re-read the colours; skip while minimised
  if (!document.hidden) await run(() => window.kb.state(!device || ++ticks % 5 === 0), null, true);
  setTimeout(poll, 2000);
}

/* ---------- layout ---------- */
const stage = $('stage');
const board = $('board');
let scale = 1;
let tilt = [0, 0];
const place = () => { board.style.transform = `translate(-50%, -50%) scale(${scale}) rotateX(${12 - tilt[1] * 6}deg) rotateY(${tilt[0] * 6}deg)`; };
function fit() {
  // The margins leave room for the tilt and the glow, so nothing is clipped
  scale = Math.max(.1, Math.min((stage.clientWidth * .93) / board.offsetWidth, (stage.clientHeight * .88) / board.offsetHeight, 1.7));
  place();
}
new ResizeObserver(fit).observe(stage);
if (!calm) {
  stage.addEventListener('pointermove', (e) => {
    const r = stage.getBoundingClientRect();
    tilt = [(e.clientX - r.left) / r.width - .5, (e.clientY - r.top) / r.height - .5];
    place();
  });
  stage.addEventListener('pointerleave', () => { tilt = [0, 0]; place(); });
}

function setFocus(on) {
  document.body.classList.toggle('focus', on);
  $('focus').setAttribute('aria-pressed', on);
  $('focus').textContent = on ? 'Show controls' : 'Focus';
  popover(false);
}
function popover(open) {
  $('pop').hidden = !open;
  $('more').setAttribute('aria-expanded', open);
}
$('focus').addEventListener('click', () => { setFocus(!document.body.classList.contains('focus')); $('focus').blur(); });
$('more').addEventListener('click', () => popover($('pop').hidden));
addEventListener('pointerdown', (e) => { if (!e.target.closest('#colorPanel')) popover(false); });
addEventListener('keydown', (e) => { if (e.key === 'Escape') { setFocus(false); popover(false); } });

const gpuStatus = $('gpuStatus');
function showGraphics(info) {
  const enabled = !!(info && info.ready && info.hardwareAcceleration &&
    String(info.compositing).startsWith('enabled'));
  gpuStatus.classList.toggle('on', enabled);
  gpuStatus.classList.toggle('off', !!(info && info.ready && !enabled));
  gpuStatus.querySelector('span').textContent = !info || !info.ready
    ? 'Checking graphics…'
    : enabled ? 'GPU compositing' : 'Software fallback';
}
window.kb.onGraphics(showGraphics);
window.kb.graphics().then(showGraphics).catch(() => {
  gpuStatus.classList.add('off');
  gpuStatus.querySelector('span').textContent = 'Graphics status unavailable';
});

render();
requestPreview();
poll();
