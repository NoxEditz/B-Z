'use strict';
// Full-size ANSI layout in key units. Each row: [code, legend, width] or a number = gap.
(function (root) {
  const R = [
    [0, ['Escape','Esc'], 1, ...['F1','F2','F3','F4'].map((k) => [k, k]), .5, ...['F5','F6','F7','F8'].map((k) => [k, k]), .5, ...['F9','F10','F11','F12'].map((k) => [k, k]), .25, ['PrintScreen','Prt\nSc'], ['ScrollLock','Scr\nLk'], ['Pause','Pause']],
    [1.35, ['Backquote','~\n`'], ...'1234567890'.split('').map((d, i) => ['Digit' + d, '!@#$%^&*()'[i] + '\n' + d]), ['Minus','_\n-'], ['Equal','+\n='], ['Backspace','⌫',2], .25, ['Insert','Ins'], ['Home','Home'], ['PageUp','Pg\nUp'], .25, ['NumLock','Num'], ['NumpadDivide','/'], ['NumpadMultiply','*'], ['NumpadSubtract','−']],
    [2.35, ['Tab','Tab',1.5], ...'QWERTYUIOP'.split('').map((c) => ['Key' + c, c]), ['BracketLeft','{\n['], ['BracketRight','}\n]'], ['Backslash','|\n\\',1.5], .25, ['Delete','Del'], ['End','End'], ['PageDown','Pg\nDn'], .25, ['Numpad7','7'], ['Numpad8','8'], ['Numpad9','9'], ['NumpadAdd','+',1,2]],
    [3.35, ['CapsLock','Caps',1.75], ...'ASDFGHJKL'.split('').map((c) => ['Key' + c, c]), ['Semicolon',':\n;'], ['Quote','"\n\''], ['Enter','Enter',2.25], 3.5, ['Numpad4','4'], ['Numpad5','5'], ['Numpad6','6']],
    [4.35, ['ShiftLeft','Shift',2.25], ...'ZXCVBNM'.split('').map((c) => ['Key' + c, c]), ['Comma','<\n,'], ['Period','>\n.'], ['Slash','?\n/'], ['ShiftRight','Shift',2.75], 1.25, ['ArrowUp','↑'], 1.25, ['Numpad1','1'], ['Numpad2','2'], ['Numpad3','3'], ['NumpadEnter','En\nter',1,2]],
    [5.35, ['ControlLeft','Ctrl',1.25], ['MetaLeft','Win',1.25], ['AltLeft','Alt',1.25], ['Space','',6.25], ['AltRight','Alt',1.25], ['Fn','Fn',1.25], ['ContextMenu','☰',1.25], ['ControlRight','Ctrl',1.25], .25, ['ArrowLeft','←'], ['ArrowDown','↓'], ['ArrowRight','→'], .25, ['Numpad0','0',2], ['NumpadDecimal','.']],
  ];
  const keys = [];
  for (const [y, ...items] of R) {
    let x = 0;
    for (const item of items) {
      if (typeof item === 'number') { x += item; continue; }
      const [code, label, w = 1, h = 1] = item;
      keys.push({ code, label, x, y, w, h });
      x += w;
    }
  }
  const api = { keys, width: 22.5, height: 6.35 };
  if (typeof module !== 'undefined') module.exports = api; else root.LAYOUT = api;
})(this);
