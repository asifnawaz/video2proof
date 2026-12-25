// Makes the golden films of the 2D checks, each as small as it can be: node make.mjs (writes beside this file).
// Then VIDEO2PROOF_BLESS=1 cargo test -p video2proof-2d --test golden writes the reports; read them before you keep them.
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const here = dirname(fileURLToPath(import.meta.url));
const white = [255, 255, 255, 1], dark = [20, 30, 60, 1], red = [230, 80, 60, 1];
const text = (id, string, x, y, w, px, paint = white, more = {}) => ({ id, kind: 'text', box: [x, y, w, px * 0.875], paint, text: { string, px, family: 'Inter' }, ...more });
const fill = (id, box, paint, more = {}) => ({ id, kind: 'fill', box, paint, ...more });
const sky = fill('sky', [0, 0, 1080, 1920], dark);
function film(name, { fps = 10, duration = 1, header = {}, intent, at }) {
  const n = Math.round(fps * duration);
  const lines = [{ type: 'header', format: 1, size: [1080, 1920], fps, duration, sampling: 'frames', ...header }];
  if (intent) lines.push({ type: 'intent', ...intent });
  for (let k = 0; k < n; k++) { const s = at(k / fps, k); lines.push({ type: 'sample', t: k / fps, ...(Array.isArray(s) ? { ops: s } : s) }); }
  lines.push({ type: 'end', samples: n });
  const round = (key, v) => (typeof v === 'number' && key !== 't' ? Math.round(v * 1e3) / 1e3 : v);
  writeFileSync(join(here, name + '.jsonl'), lines.map((l) => JSON.stringify(l, round)).join('\n') + '\n');
}
const safe = { safe: { text: [64, 268, 952, 980] } };
const still = (...ops) => () => ops;

// ---------- good films: each was once a false FAIL ----------
// a title slides in and rests inside, credits roll, a ticker runs at the lower edge
film('text.safe__good-moving', { duration: 2, header: safe, at: (t) => [sky, text('title', 'Leaves at nine', 90 - 1600 * Math.max(0, 0.5 - t), 300, 700, 96), text('credits', 'Drawn by hand', 300, 1920 - 900 * t, 480, 64), text('ticker', 'Rain at noon', 1080 - 700 * t, 1800, 500, 48)] });
// the spoken word of a caption in another colour over its line, a big pale number, letters that lean on each other
film('text.overlap__good-drawn-again', { duration: 1.5, at: (t, k) => {
  const [word, x, w] = [['hello', 100, 190], ['big', 310, 120], ['world', 450, 210]][Math.floor(k / 5)];
  return [sky, text('line', 'hello big world', 100, 900, 560, 80), text('spoken', word, x - 4, 897, w + 8, 86, [255, 220, 60, 1]), text('number', '01', 80, 300, 380, 320, white, { alpha: 0.12 }), text('heading', 'First stop', 100, 400, 520, 110),
    text('a', 'A', 100, 1200, 80, 100), text('v', 'V', 150, 1200, 80, 100)];
} });
film('text.contrast__good-pale-number', { header: { background: dark }, at: still(text('number', '01', 80, 300, 380, 320, white, { alpha: 0.12 }), text('heading', 'First stop', 100, 700, 520, 110)) });
const contact = { contacts: [{ a: 'op:ball', on: 'op:road', from: 0, to: 1 }] }, road = fill('road', [0, 1500, 1080, 420], [60, 60, 70, 1]);
film('box.contact__good-squash', { intent: contact, at: (t) => { const w = 200 + 40 * Math.sin(12 * t), h = 40000 / w; return [road, fill('ball', [500 - w / 2, 1500 - h, w, h], red)]; } });

// words that light up over their line, which can be read all the time: the last one is lit for a moment only
const lit = [['Boats', 90, 170], ['leave', 280, 150], ['at', 450, 60], ['nine', 530, 130]];
film('text.last__good-lit', { duration: 2, at: (t, k) => (k < 14 ? [sky, text('line', 'Boats leave at nine', 90, 900, 570, 64, [130, 140, 170, 1]), ...lit.filter((_, i) => k >= 4 * i).map(([s, x, w]) => text('lit-' + s, s, x, 900, w, 64))] : [sky]) });

// ---------- bad films ----------
film('text.overlap__bad', { at: still(sky, text('title', 'Leaves at nine', 90, 300, 700, 96), text('stop', 'Platform 4', 90, 343, 360, 64)) });
film('text.contrast__bad', { at: still(sky, text('faint', 'Next one at ten', 90, 600, 560, 64, [70, 80, 110, 1])) });
film('text.font__bad', { header: { fonts: [{ family: 'Inter', loaded: false }] }, at: still(sky, text('title', 'Leaves at nine', 90, 300, 700, 96)) });
film('text.size__bad', { at: still(sky, text('note', 'Mind the gap', 90, 900, 200, 24)) });
film('text.time__bad', { duration: 2, at: (t) => (t < 0.5 ? [sky, text('note', 'The next one leaves at ten', 90, 900, 800, 64)] : [sky]) });
// the last word comes at 1.2 s and the page is gone at 1.4 s
film('text.last__bad', { duration: 2, at: (t, k) => (k < 14 ? [sky, ...lit.filter((_, i) => k >= 4 * i).map(([s, x, w]) => text(s, s, x, 900, w, 64))] : [sky]) });
film('text.hidden__bad', { at: still(sky, text('title', 'Leaves at nine', 90, 300, 700, 96), fill('card', [500, 250, 500, 300], red)) });
film('box.frame__bad', { intent: { subjects: [{ of: 'op:bus', frame: 'whole' }] }, at: (t) => [sky, fill('bus', [600 + 400 * t, 1300, 300, 200], red)] });
film('box.size__bad', { intent: { subjects: [{ of: 'op:bird', min_height: 0.05 }] }, at: still(sky, fill('bird', [500, 760, 80, 40], white)) });
film('box.hidden__bad', { intent: { subjects: [{ of: 'op:sign', min_visible: 0.6 }] }, at: still(sky, fill('sign', [700, 1100, 160, 100], white), fill('tree', [760, 1000, 120, 500], [40, 140, 80, 1])) });
film('box.opaque__bad', { intent: { subjects: [{ of: 'op:card', opaque: true }] }, at: still(sky, fill('card', [100, 880, 640, 100], white, { alpha: 0.5 })) });
film('box.apart__bad', { intent: { apart: [{ a: 'op:bus', b: 'op:tree' }] }, at: (t) => [sky, fill('tree', [900, 1000, 120, 500], [40, 140, 80, 1]), fill('bus', [400 + 400 * t, 1300, 300, 200], red)] });
film('box.inside__bad', { intent: { inside: [{ a: 'op:label', b: 'op:card' }] }, at: still(sky, fill('card', [100, 880, 400, 100], white), text('label', 'Seats at the front', 120, 902, 500, 56, dark)) });
film('box.contact__bad', { intent: contact, at: (t) => [road, fill('ball', [300 + 40 * t, 1300, 200, 200], red)] });
film('frame.still__bad', { fps: 2, duration: 4, at: still(sky, fill('bus', [100, 1300, 300, 200], red)) });
film('frame.blank__bad', { duration: 2, at: (t) => (t < 1 ? [sky] : []) });
// a sky of two fills that were meant to be one colour
film('frame.seam__bad', { at: still(fill('sky', [0, 0, 1080, 700], [150, 190, 220, 1]), fill('haze', [0, 700, 1080, 1220], [158, 200, 232, 1])) });
film('move.jump__bad', { at: (t) => [sky, fill('bus', [t < 0.5 ? 100 : 700, 1300, 300, 200], red)] });
const grid = (v, more = {}) => ({ pixels: { cols: 2, rows: 2, lum: [v, v, v, v], white: 0, black: 0, ...more } });
film('pixel.flash__bad', { at: (t, k) => grid(k % 2 ? 0.9 : 0.1, k ? { diff: 90 } : {}) });
film('pixel.freeze__bad', { duration: 3, at: (t, k) => grid(0.4, k ? { diff: t < 0.5 ? 6 : 0 } : {}) });
// 6 x 8 tiles, in tenths of a level: a bar goes down one row a frame while moves(k); and all tiles sway
const tiled = (moves, sway = 0) => { let row = 0; return (t, k) => { if (k && moves(k)) row = (row + 1) % 8; const s = Math.round(sway * Math.sin(k)); return grid(0.4, { ...(k ? { diff: 0.6 } : {}), tiles: { cols: 6, rows: 8, luma: Array.from({ length: 48 }, (_, i) => (Math.floor(i / 6) === row ? 1800 : 600) + s) } }); }; };
film('pixel.still__bad', { duration: 4, at: tiled((k) => k <= 10 || k > 36, 5) });
film('pixel.dull__bad', { fps: 4, duration: 12, at: tiled((k) => k > 45, 30) });
film('pixel.rest__bad', { fps: 4, duration: 6, at: tiled((k) => k % 4 !== 0) });
film('pixel.black__bad', { at: (t, k) => grid(0, { black: 1, ...(k ? { diff: 0.2 } : {}) }) });
film('pixel.clip__bad', { at: (t, k) => grid(0.7, { white: 0.4, ...(k ? { diff: 3 } : {}) }) });
