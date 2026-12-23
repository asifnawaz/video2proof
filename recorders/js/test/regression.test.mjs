// The films of the regression set are what the recorders write today.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { films2d, films3d } from '../../../regression/make.mjs';

const KEPT = new URL('../../../regression/films/', import.meta.url);

test('the 2D films of the regression set are recorded the same again', async () => {
  const films = await films2d();
  assert.deepEqual(films.map(([n]) => n).sort(), readdirSync(new URL('2d/', KEPT)).sort());
  for (const [name, text] of films) assert.ok(text === readFileSync(new URL('2d/' + name, KEPT), 'utf8'), name + ': run node regression/make.mjs 2d and look at what changed');
});

// the last digits of a sine may differ from browser to browser, so numbers are compared and not letters
test('the 3D films of the regression set are recorded the same again', async (t) => {
  const films = await films3d();
  if (!films) return t.skip('needs a browser, and VIDEO2PROOF_THREE set to a three.module.js');
  assert.deepEqual(films.map(([n]) => n).sort(), readdirSync(new URL('3d/', KEPT)).sort());
  const same = (a, b) => {
    if (typeof a === 'number' && typeof b === 'number') return Math.abs(a - b) <= 1e-4 * Math.max(1, Math.abs(a));
    if (a === null || b === null || typeof a !== 'object' || typeof b !== 'object') return a === b;
    const k = Object.keys(a);
    return k.length === Object.keys(b).length && k.every((x) => same(a[x], b[x]));
  };
  const lines = (s) => s.trim().split('\n').map((l) => JSON.parse(l));
  for (const [name, text] of films) assert.ok(same(lines(text), lines(readFileSync(new URL('3d/' + name, KEPT), 'utf8'))), name);
});
