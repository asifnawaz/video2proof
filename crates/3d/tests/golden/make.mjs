// Writes the golden films and the demo films of a walking person: node crates/3d/tests/golden/make.mjs
// The person is made by formula: the hips go on evenly, a foot stands still or swings, and the knee follows from both.
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const here = fileURLToPath(new URL('.', import.meta.url));
const round = (v) => Math.round(v * 1e4) / 1e4 || 0;
// a turn about x (left of the person is +x, up is +y, it walks along +z), and a place
const matrix = (a, x, y, z) => [1, 0, 0, 0, 0, Math.cos(a), Math.sin(a), 0, 0, -Math.sin(a), Math.cos(a), 0, x, y, z, 1].map(round);
const [THIGH, SHIN, UPPER, LOWER] = [0.45, 0.43, 0.28, 0.25];
const names = ['Hips', 'Spine', 'Neck', 'Head'];
const parents = [undefined, 0, 1, 2];
const rests = [[0, 0.9, 0], [0, 0.45, 0], [0, 0.1, 0], [0, 0.12, 0]];
for (const [side, s] of [['Left', 1], ['Right', -1]]) {
  const b = names.length;
  names.push(...['UpperArm', 'LowerArm', 'Hand', 'UpperLeg', 'LowerLeg', 'Foot', 'Toes'].map((n) => side + n));
  parents.push(1, b, b + 1, 0, b + 3, b + 4, b + 5);
  rests.push([0.18 * s, 0, 0], [0, -UPPER, 0], [0, -LOWER, 0], [0.09 * s, 0, 0], [0, -THIGH, 0], [0, -SHIN, 0], [0, -0.06, 0.14]);
}
const SPEED = 1; // m/s; a step takes half a second, and a foot stands for 0.6 s
/** Where an ankle is: [z, height]. */
function foot(t, side) {
  const u = t + (side ? 0.5 : 0) + 0.3;
  const n = Math.floor(u);
  const at = n - (side ? 0.5 : 0); // the middle of the time in which it stands
  const p = Math.max(0, (u - n - 0.6) / 0.4);
  const s = p * p * (3 - 2 * p);
  return [SPEED * (at + s), 0.08 + 0.1 * Math.sin(Math.PI * p)];
}
function pose(t, fault) {
  const skid = fault.slide ? 0.8 * Math.max(0, Math.min(0.4, t - fault.slide)) : 0;
  const z = SPEED * t;
  const m = [matrix(0, 0, 0.9, z + skid), matrix(0, 0, 1.35, z + skid), matrix(0, 0, 1.45, z + skid), matrix(0, 0, 1.57, z + skid)];
  for (const side of [0, 1]) {
    const x = side ? -1 : 1;
    // the arm: down, and swinging against the leg
    const swing = 0.35 * Math.sin(2 * Math.PI * t) * (side ? -1 : 1);
    const elbow = swing - 0.3 - (side && fault.snap && Math.abs(t - fault.snap) < 0.01 ? 0.8 : 0);
    const [sy, sz] = [1.35, z + skid];
    const [ey, ez] = [sy - UPPER * Math.cos(swing), sz - UPPER * Math.sin(swing)];
    m.push(matrix(swing, 0.18 * x, sy, sz), matrix(elbow, 0.18 * x, ey, ez));
    m.push(matrix(elbow, 0.18 * x, ey - LOWER * Math.cos(elbow), ez - LOWER * Math.sin(elbow)));
    // the leg: two bones from the hip to the ankle, with the knee in front
    const [fz, fy] = foot(t, side);
    const [dy, dz] = [0.9 - fy, fz - z];
    const d = Math.hypot(dy, dz);
    const open = Math.acos((THIGH * THIGH + d * d - SHIN * SHIN) / (2 * THIGH * d));
    const back = !side && fault.joint && t >= fault.joint - 0.001 && t < fault.joint + 0.299 ? -1 : 1;
    const a = Math.atan2(dz, dy) + back * open;
    const [ky, kz] = [0.9 - THIGH * Math.cos(a), z + THIGH * Math.sin(a)];
    const b = Math.atan2(fz - kz, ky - fy);
    m.push(matrix(-a, 0.09 * x, 0.9, z + skid), matrix(-b, 0.09 * x, ky, kz + skid));
    m.push(matrix(0, 0.09 * x, fy, fz + skid), matrix(0, 0.09 * x, fy - 0.06, fz + 0.14 + skid));
  }
  return m;
}
// a table beside the way; with the fault it reaches 6 cm further than the left arm
const table = (fault) => ({ type: 'node', id: 'table', bounds: [[fault.through ? 0.12 : 0.3, 0.91, 1], [0.9, 0.95, 1.4]], solid: 'box' });
function film(path, fault, fps = 20, seconds = 1.8) {
  const n = Math.round(fps * seconds);
  const joints = names.map((name, k) => ({ name, ...(parents[k] === undefined ? {} : { parent: parents[k] }), rest: matrix(0, ...rests[k]) }));
  const lines = [
    { type: 'header', format: 1, size: [1920, 1080], fps, duration: n / fps, sampling: 'frames', recorder: 'demo' },
    { type: 'rig', id: 'walker', joints },
    ...(fault.table ? [table(fault)] : []),
    { type: 'intent', humans: [{ rig: 'walker', floor: 0 }] },
    ...Array.from({ length: n }, (_, i) => ({ type: 'sample', t: round(i / fps), ...(fault.table ? { nodes: { table: { world: matrix(0, 0, 0, 0) } } } : {}), rigs: { walker: pose(i / fps, fault) } })),
    { type: 'end', samples: n },
  ];
  writeFileSync(path, lines.map((l) => JSON.stringify(l)).join('\n') + '\n');
}
film(here + 'rig.snap__bad.jsonl', { snap: 1 });
film(here + 'human.joint__bad.jsonl', { joint: 0.4 });
film(here + 'human.slide__bad.jsonl', { slide: 1.2 });
film(here + 'rig.through__bad.jsonl', { table: true, through: true });
const demo = here + '../../../cli/demo/';
film(demo + 'good-person.jsonl', { table: true });
film(demo + 'bad-person.jsonl', { snap: 1, joint: 0.4, slide: 1.2, table: true, through: true });
