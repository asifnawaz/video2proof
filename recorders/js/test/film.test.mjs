import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Film } from '../film.mjs';

const BIN = process.env.VIDEO2PROOF_BIN;

test('good: a sound comes after the intent and before the samples, once, and the reader takes it', () => {
  const f = new Film({ size: [64, 36], fps: 10, duration: 0.1 });
  const line = { rate: 48000, channels: 1, duration: 0.01, level: [-2000, -2000], edge: [-4000, -4000], peak: [-1000] };
  f.sample(0, { ops: [] }).sound({ ...line, duration: 9 }).sound(line).intent({ cues: [{ at: 0, name: 'tap' }] });
  const lines = f.toJSONL().trim().split('\n').map((l) => JSON.parse(l));
  assert.deepEqual(lines.map((l) => l.type), ['header', 'intent', 'sound', 'sample', 'end']);
  assert.equal(lines[2].duration, 0.01);
  if (!BIN) return;
  const p = join(mkdtempSync(join(tmpdir(), 'fl-')), 'sound.jsonl'); writeFileSync(p, f.toJSONL());
  const r = spawnSync(BIN, ['check', p, '--only', 'sound.peak'], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr + r.stdout);
  assert.match(r.stdout, /1 pass/);
});
