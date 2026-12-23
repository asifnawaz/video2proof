import test from 'node:test';
import assert from 'node:assert/strict';
import { mul, invert, IDENTITY, viewFromWorld, transformBox } from '../mat4.mjs';

let seed = 99; const rnd = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296) * 2 - 1;

test('property: m * inverse(m) is the identity for 500 random matrices; singular gives null', () => {
  for (let i = 0; i < 500; i++) {
    const m = Array.from({ length: 16 }, rnd);
    const inv = invert(m);
    if (!inv) continue;
    const p = mul(m, inv);
    const cond = Math.max(...inv.map(Math.abs));
    for (let k = 0; k < 16; k++) assert.ok(Math.abs(p[k] - IDENTITY[k]) < 1e-9 * Math.max(1, cond), 'matrix ' + i);
  }
  assert.equal(invert(new Array(16).fill(0)), null);
});

test('good: viewFromWorld equals the inverse of a rigid matrix; bad: scale and shear are refused', () => {
  const a = 0.7, c = Math.cos(a), s = Math.sin(a);
  const w = [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 3, -2, 5, 1];
  const v = viewFromWorld(w), inv = invert(w);
  for (let k = 0; k < 16; k++) assert.ok(Math.abs(v[k] - inv[k]) < 1e-12);
  assert.throws(() => viewFromWorld([2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]), /scale/);
  assert.throws(() => viewFromWorld([1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]), /scale|sheared/);
});

test('good: transformBox of a turned unit box has the right bounds', () => {
  const a = Math.PI / 4, c = Math.cos(a), s = Math.sin(a);
  const b = transformBox([c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1], [[-1, -1, -1], [1, 1, 1]]);
  assert.ok(Math.abs(b[1][0] - Math.SQRT2) < 1e-12 && Math.abs(b[0][2] + 1) < 1e-12);
});
