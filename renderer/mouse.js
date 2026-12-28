'use strict';
(() => {
  // DPI values as listed by the maker's software; the mouse stores the position in this list
  const DPI = [500, 800, 1000, 1200, 1600, 2000, 2400, 3200, 4000, 4800, 6400, 8000];
  // Light effects 1-7, in the order the maker's software numbers them
  const MODES = ['DPI colour', 'Colorful', 'Neon', 'Dynamic zone', 'Waltz', '4 seasons', 'Effect off'];
  // Button slots in the mouse memory, and the standard mouse buttons they can send
  const SLOTS = [[0, 'Left'], [2, 'Right'], [1, 'Wheel click'], [3, 'Back'], [4, 'Forward']];
  const SENDS = { m1: 'Left click', m2: 'Right click', m4: 'Middle click', m8: 'Back', m16: 'Forward' };
  const $ = (id) => document.getElementById(id);
  let draft = null;
  let dirty = false;
  let busy = false;
  let profile = 0;

  const el = (tag, props = {}, ...kids) => { const n = Object.assign(document.createElement(tag), props); n.append(...kids); return n; };
  const option = (value, text) => el('option', { value, textContent: text });
  const edited = () => { dirty = true; render(); };

  // What the mouse reports, turned into what the controls edit
  const toDraft = (s) => ({ ...s, buttons: s.buttons.map((set) => set.map(([type, code]) => (type === 1 && SENDS[`m${code}`] ? `m${code}` : 'o'))) });

  function render() {
    $('mApply').disabled = !draft || busy;
    $('mRestore').disabled = busy;
    $('mApply').classList.toggle('dirty', dirty);
    if (!draft) return;
    const color = draft.colors[draft.current];
    document.body.style.setProperty('--level', color);
    $('mName').textContent = `${DPI[draft.dpi[draft.current]]} DPI`;
    $('levels').replaceChildren(...Array.from({ length: draft.steps }, (_, i) => {
      const pick = el('input', { type: 'radio', name: 'level', checked: i === draft.current, ariaLabel: `Use level ${i + 1}` });
      pick.onchange = () => { draft.current = i; edited(); };
      const value = el('select', { ariaLabel: `DPI of level ${i + 1}` }, ...DPI.map((d, n) => option(n, `${d} DPI`)));
      value.value = draft.dpi[i];
      value.onchange = () => { draft.dpi[i] = +value.value; edited(); };
      const tint = el('input', { type: 'color', value: draft.colors[i].toLowerCase(), ariaLabel: `Colour of level ${i + 1}` });
      tint.onchange = () => { draft.colors[i] = tint.value.toUpperCase(); edited(); };
      return el('div', { className: 'level' }, pick, el('span', { textContent: `Level ${i + 1}` }), value, tint);
    }));
    $('steps').value = draft.steps;
    $('steps').style.setProperty('--fill', `${(draft.steps - 2) * 20}%`);
    [...$('profile').children].forEach((b, i) => b.classList.toggle('sel', i === profile));
    $('binds').replaceChildren(...SLOTS.map(([slot, label]) => {
      const now = draft.buttons[profile][slot];
      const list = el('select', { ariaLabel: `${label} button does` }, option('o', 'Original'), ...Object.entries(SENDS).map(([v, t]) => option(v, t)));
      list.value = now;
      list.onchange = () => { draft.buttons[profile][slot] = list.value; edited(); };
      const row = el('div', { className: 'bind' }, el('span', { textContent: label }), list);
      const spot = document.querySelector(`#mouse [data-b="${slot}"]`);
      row.onpointerenter = () => spot.classList.add('hot');
      row.onpointerleave = () => spot.classList.remove('hot');
      return row;
    }));
    $('light').checked = draft.light;
    [...$('modes').children].forEach((b, i) => b.classList.toggle('sel', i + 1 === draft.effect));
    $('mSpeed').value = draft.speed;
    $('mSpeed').style.setProperty('--fill', `${(draft.speed / 6) * 100}%`);
    $('mouse').classList.toggle('dark', !draft.light || draft.effect === 7);
    $('mouse').classList.toggle('breathe', draft.effect > 1 && draft.effect < 7);
    $('mouse').style.setProperty('--period', `${4 - draft.speed * 0.5}s`);
  }

  async function run(action, done) {
    if (busy) return;
    busy = true;
    render();
    $('mStatus').textContent = done ? 'Talking to the mouse…' : '';
    const res = await action();
    busy = false;
    if (res.ok) {
      draft = toDraft(res.state);
      dirty = false;
      $('mNow').textContent = 'Mouse connected. This is what it has stored.';
      $('mStatus').textContent = done || '';
    } else {
      $('mNow').textContent = draft ? 'Mouse connected.' : res.error;
      $('mStatus').textContent = res.error;
    }
    render();
  }

  function show(mouse) {
    document.body.classList.toggle('mouse', mouse);
    $('mouseView').hidden = !mouse;
    $('keysMain').hidden = mouse;
    $('tabKeys').classList.toggle('sel', !mouse);
    $('tabMouse').classList.toggle('sel', mouse);
    // Read on opening, unless there are changes waiting to be applied
    if (mouse && !dirty) run(() => window.ms.state());
  }
  $('tabKeys').onclick = () => show(false);
  $('tabMouse').onclick = () => show(true);

  $('modes').append(...MODES.map((name, i) => el('button', { type: 'button', textContent: name, onclick: () => { if (draft) { draft.effect = i + 1; edited(); } } })));
  [...$('profile').children].forEach((b, i) => { b.onclick = () => { profile = i; render(); }; });
  $('steps').oninput = (e) => { if (draft) { draft.steps = +e.target.value; draft.current = Math.min(draft.current, draft.steps - 1); edited(); } };
  $('light').onchange = (e) => { if (draft) { draft.light = e.target.checked; edited(); } };
  $('mSpeed').oninput = (e) => { if (draft) { draft.speed = +e.target.value; edited(); } };
  $('match').onclick = () => { if (draft) { draft.colors = draft.colors.map(() => document.getElementById('picker').value.toUpperCase()); edited(); } };
  $('savePreset').onclick = () => {
    if (!draft) return;
    try { localStorage.setItem('mousePreset', JSON.stringify(draft)); $('mStatus').textContent = 'Preset saved on this PC.'; } catch { $('mStatus').textContent = 'Could not save the preset.'; }
  };
  $('loadPreset').onclick = () => {
    let saved = null;
    try { saved = JSON.parse(localStorage.getItem('mousePreset')); } catch { /* no usable preset */ }
    if (!saved || !draft) { $('mStatus').textContent = 'No preset saved yet.'; return; }
    draft = saved;
    edited();
    $('mStatus').textContent = 'Preset loaded. Press Apply to mouse to use it.';
  };
  $('mApply').onclick = () => {
    if (!draft.buttons.every((set) => SLOTS.some(([slot]) => set[slot] === 'm1'))) { $('mStatus').textContent = 'Keep at least one button set to left click.'; return; }
    run(() => window.ms.apply(draft), 'Applied and checked by reading it back.');
  };
  $('mRestore').onclick = () => run(() => window.ms.restore(), 'Original mouse settings restored.');

  // Live button test: press a real button and it lights up on the drawing
  const spot = (n) => document.querySelector(`#mouse [data-b="${n}"]`);
  addEventListener('mousedown', (e) => { if (document.body.classList.contains('mouse')) { spot(e.button)?.classList.add('down'); if (e.button > 2) e.preventDefault(); } });
  addEventListener('mouseup', (e) => { spot(e.button)?.classList.remove('down'); if (e.button > 2) e.preventDefault(); });

  // Report rate, from the timestamps of the movement events
  let times = [];
  $('mStage').addEventListener('pointermove', (e) => {
    for (const p of e.getCoalescedEvents()) times.push(p.timeStamp);
    times = times.filter((t) => e.timeStamp - t < 500);
    if (times.length > 20) $('hz').textContent = Math.round((times.length - 1) * 1000 / (times[times.length - 1] - times[0]));
  });
  render();
})();
