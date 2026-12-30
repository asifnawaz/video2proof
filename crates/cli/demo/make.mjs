// Makes the six demo films: node make.mjs (writes beside this file).
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url));
const r6 = (x) => (typeof x === 'number' ? Math.round(x * 1e6) / 1e6 + 0 : Array.isArray(x) ? x.map(r6) : x && typeof x === 'object' ? Object.fromEntries(Object.entries(x).map(([k, v]) => [k, r6(v)])) : x);
const save = (name, lines) => writeFileSync(join(here, name + '.jsonl'), lines.map((l) => JSON.stringify(r6(l))).join('\n') + '\n');

// ---------- 2D: a bus leaves its stop ----------
const text = (id, string, x, y, w, px, paint, family = 'Inter') => ({ id, kind: 'text', box: [x, y, w, px * 0.875], paint, text: { string, px, family } });
const fill = (id, box, paint, more = {}) => ({ id, kind: 'fill', box, paint, ...more });
const white = [255, 255, 255, 1], dark = [20, 30, 60, 1];
function flat(bad) {
  const fps = 10, duration = 3, n = fps * duration;
  const lines = [
    { type: 'header', format: 1, size: [1080, 1920], fps, duration, sampling: 'frames', safe: { text: [64, 268, 952, 980] }, fonts: [{ family: 'Inter', loaded: true }, { family: 'Poster', loaded: !bad }], recorder: 'demo' },
    { type: 'intent',
      subjects: [{ of: 'op:bus', frame: 'whole', min_height: 0.05 }, { of: 'op:bird', min_height: bad ? 0.05 : 0.01 }, { of: 'op:sign', min_visible: 0.6 }, { of: 'op:card', opaque: true }],
      contacts: [{ a: 'op:crate', on: 'op:road', from: 0, to: duration }], apart: [{ a: 'op:bus', b: 'op:tree' }], inside: [{ a: 'op:label', b: 'op:card' }] },
  ];
  for (let k = 0; k < n; k++) {
    const t = k / fps;
    const ops = [
      fill('sky', [0, 0, 1080, 1500], dark),
      fill('road', [0, 1500, 1080, 420], [60, 60, 70, 1]),
      fill('bird', [500 + 40 * t, 760, 80, 40], [230, 230, 240, 1]),
      fill('sign', bad ? [880, 1100, 160, 100] : [700, 1100, 160, 100], [240, 200, 80, 1]),
      fill('tree', [900, 1000, 120, 500], [40, 140, 80, 1]),
      fill('crate', [900, bad ? 1350 : 1380, 120, 120], [180, 120, 70, 1]),
      fill('bus', [(bad ? 700 : 100) + (bad ? 200 : 110) * t, 1300, 300, 200], [230, 80, 60, 1]),
      fill('card', [100, 880, bad ? 400 : 640, 100], [245, 245, 240, 1], bad ? { alpha: 0.5 } : {}),
      text('label', 'Seats at the front', 120, 902, 500, 56, bad ? [0, 0, 0, 1] : dark),
      text('title', 'Leaves at nine', 90, 300, 700, 96, white, 'Poster'),
      text('platform', 'Platform 4', 90, bad ? 343 : 420, 360, 64, white),
    ];
    if (bad) ops.push(text('faint', 'Next one at ten', 90, 600, 560, 64, [70, 80, 110, 1]), text('low', 'Tickets on board', 90, 1600, 560, 64, white));
    lines.push({ type: 'sample', t, ops });
  }
  lines.push({ type: 'end', samples: n });
  return lines;
}

// ---------- 3D: a statue in a hall ----------
const place = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const box = (id, [a, b]) => ({ type: 'mesh', id, positions: [0, 1, 2, 3, 4, 5, 6, 7].map((i) => [i & 1 ? b[0] : a[0], i & 2 ? b[1] : a[1], i & 4 ? b[2] : a[2]]),
  triangles: [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]] });
// a camera that looks along -Z, turned about its own axis by roll degrees
function camera(x, y, z, roll) {
  const c = Math.cos((roll * Math.PI) / 180), s = Math.sin((roll * Math.PI) / 180), near = 0.1, far = 100, f = 1 / Math.tan((40 * Math.PI) / 360);
  return { id: 'main', view: [c, -s, 0, 0, s, c, 0, 0, 0, 0, 1, 0, -(c * x + s * y), s * x - c * y, -z, 1],
    proj: [f / (16 / 9), 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0], near, far };
}
function deep(bad) {
  const fps = 10, duration = 2, n = fps * duration;
  const statue = [[-0.5, 0, -0.5], [0.5, 1.6, 0.5]], coin = [[-0.05, -0.05, -0.01], [0.05, 0.05, 0.01]], wall = [[-4, 0, -0.1], [4, 3, 0.1]], pillar = [[-0.3, 0, -0.025], [0.3, 3, 0.025]];
  const lines = [
    { type: 'header', format: 1, size: [1920, 1080], fps, duration, sampling: 'frames', delta: true, clip_z: 'neg_one_one', depth_bits: 24, recorder: 'demo' },
    { type: 'material', id: 'clay', lit: true, color: [200, 120, 90, 1], textures: [{ slot: 'map', name: 'clay.png', loaded: !bad }] },
    { type: 'material', id: 'plaster', lit: true, color: [220, 215, 205, 1] },
    box('statue', statue), box('coin', coin), box('wall', wall), box('pillar', pillar),
    { type: 'node', id: 'statue', bounds: statue, mesh: 'statue', material: 'clay' },
    { type: 'node', id: 'coin', bounds: coin, mesh: 'coin', material: 'plaster' },
    { type: 'node', id: 'vase', bounds: statue, mesh: 'statue', material: 'plaster' },
    { type: 'node', id: 'lamp', bounds: coin, mesh: 'coin', material: 'plaster' },
    { type: 'node', id: 'wall', bounds: wall, mesh: 'wall', material: 'plaster', solid: 'box' },
    { type: 'node', id: 'pillar', bounds: pillar, mesh: 'pillar', material: 'plaster', solid: 'box' },
    { type: 'ground', id: 'floor', point: [0, 0, 0], normal: [0, 1, 0] },
    { type: 'rig', id: 'guide', rigid: true, joints: [{ name: 'hip', rest: place(0, 0, 0) }, { name: 'foot', parent: 0, rest: place(0, -1, 0) }] },
    { type: 'intent',
      subjects: [{ of: 'node:statue', frame: 'whole', min_height: 0.2 }, { of: 'node:lamp', frame: 'any' }, { of: 'node:coin', min_height: bad ? 0.2 : 0.005 }, { of: 'node:vase', min_visible: 0.6 }],
      contacts: [{ a: 'joint:guide/foot', on: 'ground:floor', from: 0, to: duration, offset: 0.1 }],
      level: { max_roll_deg: 1 }, spins: [{ of: 'node:coin', fold: 5, turns_per_second: bad ? 3 : 0.5 }] },
  ];
  for (let k = 0; k < n; k++) {
    const t = k / fps, s = { type: 'sample', t, camera: bad ? camera(0, 1.2, 8.05 - 1.5 * t, 5) : camera(0.2 * t, 1.2, 8 - 0.5 * t, 0) };
    s.rigs = { guide: bad ? [place(2 + 0.25 * t, 1.4, 1), place(2 + 0.25 * t, 0.3, 1)] : [place(2, 1.1, 1), place(2, 0.1, 1)] };
    if (k === 0) {
      s.nodes = { statue: { world: place(0, 0, 0) }, coin: { world: place(-1.2, 0.5, 0) }, vase: { world: place(1.5, 0, bad ? -5 : -1.5) }, lamp: { world: place(bad ? 50 : -1.5, 1.8, -1) },
        wall: { world: place(0, 0, -3) }, pillar: { world: bad ? place(0, 0, 6.625) : place(-2.8, 0, -1) } };
      s.lights = bad ? [] : [{ id: 'sun', kind: 'directional', intensity: 3 }, { id: 'sky', kind: 'ambient', intensity: 0.4 }];
    }
    lines.push(s);
  }
  lines.push({ type: 'end', samples: n });
  return lines;
}

// ---------- sound: a tune, a knock and a rest ----------
function heard(bad) {
  const duration = 12, long = bad ? 11 : 12, fine = 200, coarse = 10, up = bad ? 8 : 0;
  // the level of the tune in decibels: it swells a little, and is low before the knock at 8 s
  const level = (t) => {
    if (bad && (t < 1.4 || (t >= 4 && t < 6.6))) return -120;
    const knock = bad ? 8.15 : 8;
    if (t >= 7.5 && t < knock) return -44 + up;
    if (t >= knock && t < knock + 0.3) return -22 - 30 * (t - knock) + up;
    return -26 + 1.5 * Math.sin(2.5 * t) + up;
  };
  const list = (rate, f) => Array.from({ length: long * rate }, (_, k) => Math.round(100 * Math.max(-120, Math.min(120, f((k + 0.5) / rate, k)))));
  const sound = { type: 'sound', rate: 48000, channels: 2, duration: long, level: list(fine, level),
    edge: list(fine, (t, k) => (bad && k === 1900 ? -3 : level(t) - 30)), loud: list(coarse, (t) => level(t) + 3), peak: list(coarse, (t, k) => (bad && k === 95 ? 1.2 : level(t) + 14)) };
  if (bad) sound.full = [[95, 9]];
  return [{ type: 'header', format: 1, size: [1080, 1920], fps: 30, duration, sampling: 'sparse', recorder: 'demo' },
    { type: 'intent', cues: [{ at: 8, name: 'knock' }] }, sound, { type: 'sample', t: 0 }, { type: 'end', samples: 1 }];
}

save('good-sound', heard(false));
save('bad-sound', heard(true));
save('good-2d', flat(false));
save('bad-2d', flat(true));
save('good-3d', deep(false));
save('bad-3d', deep(true));
