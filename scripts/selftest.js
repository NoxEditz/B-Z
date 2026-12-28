'use strict';
const assert = require('node:assert');
const { keys, width, height } = require('../renderer/layout');

assert.strictEqual(keys.length, 104, 'a full-size ANSI keyboard has 104 keys');
assert.strictEqual(new Set(keys.map((k) => k.code)).size, keys.length, 'key codes are unique');
for (const a of keys) {
  assert(a.x >= 0 && a.x + a.w <= width + 1e-9 && a.y + a.h <= height + 1e-9, `${a.code} is inside the board`);
  for (const b of keys) {
    if (a !== b) assert(!(a.x < b.x + b.w - 1e-9 && b.x < a.x + a.w - 1e-9 && a.y < b.y + b.h - 1e-9 && b.y < a.y + a.h - 1e-9), `${a.code} overlaps ${b.code}`);
  }
}
console.log('ok');
