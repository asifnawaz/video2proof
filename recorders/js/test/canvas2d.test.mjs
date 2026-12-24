import test from 'node:test';
import assert from 'node:assert/strict';
import { Canvas2DRecorder, parseColor, parseFont, parsePath, provenFont, watchPaths } from '../canvas2d.mjs';

const mk = (o = {}) => { const r = new Canvas2DRecorder({ size: [200, 100], fps: 10, duration: 0.1, ...o }); r.beginFrame(0); return r; };
const ops = (r) => { r.endFrame(); return r.samples[0].ops; };
const near = (a, b, e = 1e-6) => assert.ok(Math.abs(a - b) <= e, a + ' vs ' + b);

test('good: fillRect under translate and scale gives the pixel box and no rings', () => {
  const r = mk(), c = r.ctx;
  c.fillStyle = '#ff0000'; c.translate(10, 20); c.scale(2, 3); c.fillRect(5, 5, 10, 4);
  const [o] = ops(r);
  assert.deepEqual(o.box, [20, 35, 20, 12]);
  assert.equal(o.rings, undefined);
  assert.deepEqual(o.paint, [255, 0, 0, 1]);
});

test('good: a turned rectangle keeps its four corners, and its box is their bounds', () => {
  const r = mk(), c = r.ctx;
  c.translate(100, 50); c.rotate(Math.PI / 4); c.fillRect(-10, -10, 20, 20);
  const [o] = ops(r);
  near(o.box[2], 20 * Math.SQRT2); near(o.box[0], 100 - 10 * Math.SQRT2);
  assert.equal(o.rings[0].length, 4);
});

test('good: save and restore bring back alpha, transform and paint; alpha lands on the op', () => {
  const r = mk(), c = r.ctx;
  c.fillStyle = 'rgb(0, 128, 255)'; c.save(); c.globalAlpha = 0.5; c.translate(7, 0); c.fillRect(0, 0, 1, 1); c.restore(); c.fillRect(0, 0, 1, 1);
  const o = ops(r);
  assert.equal(o[0].alpha, 0.5); assert.equal(o[0].box[0], 7);
  assert.equal(o[1].alpha, undefined); assert.equal(o[1].box[0], 0);
});

test('good: tag names the next operations, tag(id, fn) only inside fn', () => {
  const r = mk(), c = r.ctx;
  r.tag('a'); c.fillRect(0, 0, 1, 1); r.tag(null); c.fillRect(0, 0, 1, 1); r.tag('b', () => c.fillRect(0, 0, 1, 1)); c.fillRect(0, 0, 1, 1);
  assert.deepEqual(ops(r).map((o) => o.id), ['a', undefined, 'b', undefined]);
});

test('good: a rectangle clip is exact; a rectangle that fills a path clip has the shape of the clip', () => {
  const r = mk(), c = r.ctx;
  c.save(); c.beginPath(); c.rect(10, 10, 50, 50); c.clip(); c.fillRect(0, 0, 200, 100); c.restore();
  c.save(); c.beginPath(); c.arc(100, 50, 20, 0, 2 * Math.PI); c.clip(); c.fillRect(0, 0, 200, 100);
  c.fillRect(95, 45, 10, 10); c.fillRect(110, 45, 30, 10); c.fillRect(150, 45, 30, 10); c.fillRect(81, 31, 3, 3); c.restore();
  const [a, b, inner, cut, ...rest] = ops(r);
  assert.deepEqual(a.clip, [10, 10, 50, 50]); assert.equal(a.inexact, undefined);
  assert.equal(b.inexact, undefined); assert.ok(b.rings[0].length > 12 && b.box[2] > 39 && b.box[2] < 40.1);
  assert.equal(inner.inexact, undefined, 'wholly in the disc'); assert.equal(cut.inexact, true, 'cut by the rim');
  assert.equal(rest.length, 0, 'what lies beside the clip, or in the corner of its box, is not painted');
});

test('good: a text in a card with a round clip is exact where the card has straight sides', () => {
  const real = { font: '', measureText: () => ({ width: 50, actualBoundingBoxLeft: 0, actualBoundingBoxRight: 50, actualBoundingBoxAscent: 10, actualBoundingBoxDescent: 0 }) };
  const r = mk({ ctx: real, fontLoaded: () => true }), c = r.ctx;
  c.beginPath(); c.roundRect(10, 10, 180, 60, 15); c.clip(); c.font = '20px serif';
  c.fillText('in', 60, 50); c.fillText('half out below', 60, 75); c.fillText('corner', 5, 20);
  assert.deepEqual(ops(r).map((o) => !!o.inexact), [false, false, true]);
});

// a stand-in for the class of the browser
class Native { constructor(d) { this.d = d; } }
for (const n of ['moveTo', 'lineTo', 'rect', 'roundRect', 'arc', 'ellipse', 'arcTo', 'quadraticCurveTo', 'bezierCurveTo', 'closePath', 'addPath']) Native.prototype[n] = function () {};
const scope = { Path2D: Native };
watchPaths(scope);
const { Path2D } = scope;

test('good: a Path2D is recorded with its shape and paint, also from SVG data, a copy and addPath', () => {
  const r = mk(), c = r.ctx, p = new Path2D(); p.roundRect(20, 10, 100, 60, 8);
  assert.ok(p instanceof Native && p instanceof Path2D);
  c.fillStyle = '#fff'; c.translate(5, 0); c.fill(p);
  c.fill(new Path2D('M10 10h20v30h-20z')); c.fill(new Path2D(p));
  const q = new Path2D(); q.addPath(new Path2D('M0 0H10V10H0Z'), { a: 2, b: 0, c: 0, d: 2, e: 30, f: 0 }); c.fill(q); c.stroke(q);
  c.beginPath(); c.rect(0, 0, 9, 9); c.fill(q); c.fill();
  const o = ops(r);
  assert.deepEqual(o.map((x) => x.box.map(Math.round)), [[25, 10, 100, 60], [15, 10, 20, 30], [25, 10, 100, 60], [35, 0, 20, 20], [34, -1, 21, 21], [35, 0, 20, 20], [5, 0, 9, 9]]);
  assert.deepEqual(o[0].paint, [255, 255, 255, 1]); assert.ok(o.every((x) => !x.inexact));
});

test('bad: a Path2D from before the recorder, unknown calls and pictures without a size may be anywhere in the clip', () => {
  const real = { fill() {}, drawImage() {}, drawNew() {} };
  const r = mk({ ctx: real }), c = r.ctx;
  c.fill(new Native('M0 0')); c.beginPath(); c.rect(10, 10, 20, 20); c.clip(); c.stroke(new Native()); c.drawImage({}, 0, 0); c.drawNew();
  const o = ops(r);
  assert.deepEqual(o.map((x) => x.box), [[0, 0, 200, 100], [10, 10, 20, 20], [10, 10, 20, 20], [10, 10, 20, 20]]);
  assert.ok(o.every((x) => x.inexact && x.paint === undefined));
  assert.equal(r.film().header.ext.recorder_notes.length, 3);
});

test('good: putImageData is exact: its place in pixels, and its colours', () => {
  const r = mk(), c = r.ctx, im = (w, h, f) => { const d = new Uint8ClampedArray(4 * w * h); for (let i = 0; i < d.length; i++) d[i] = f(i); return { width: w, height: h, data: d }; };
  c.scale(3, 3); c.globalAlpha = 0.5; c.beginPath(); c.rect(0, 0, 1, 1); c.clip();
  c.putImageData(im(40, 20, () => 255), 10, 90); c.putImageData(im(4, 4, (i) => (i % 4 === 3 ? 255 : i)), 0, 0, 1, 1, 2, 2); c.putImageData(im(2, 2, () => 9), 0, 0);
  const [a, b, d] = ops(r);
  assert.deepEqual(a, { kind: 'fill', box: [10, 90, 40, 10], paint: [255, 255, 255, 1] });
  assert.deepEqual(b, { kind: 'image', box: [1, 1, 2, 2], paint: { range: [[20, 21, 22, 1], [40, 41, 42, 1]] } });
  assert.equal(d.inexact, true, 'it takes away what was there');
});

test('good: outlined text has the width of its line and a box that holds it', () => {
  const real = { font: '', measureText: () => ({ width: 90, actualBoundingBoxLeft: 0, actualBoundingBoxRight: 90, actualBoundingBoxAscent: 30, actualBoundingBoxDescent: 8 }) };
  const r = mk({ ctx: real, fontLoaded: () => true }), c = r.ctx;
  c.font = '40px serif'; c.lineWidth = 12; c.strokeStyle = '#000'; c.strokeText('Wait', 20, 50);
  const [o] = ops(r);
  assert.deepEqual([o.box, o.width, o.inexact, o.paint], [[14, 14, 102, 50], 12, undefined, [0, 0, 0, 1]]);
});

test('bad: a blend mode that takes away what is around the thing covers all of the clip', () => {
  const r = mk(), c = r.ctx;
  c.globalCompositeOperation = 'source-in'; c.fillRect(5, 5, 5, 5);
  const [o] = ops(r);
  assert.deepEqual([o.box, o.inexact, o.paint], [[0, 0, 200, 100], true, undefined]);
});

test('parsePath: relative and absolute, repeated numbers, mirrored control points, arcs with packed flags', () => {
  assert.deepEqual(parsePath('m1,2 3 4-1-1z'), [['moveTo', [1, 2]], ['lineTo', [4, 6]], ['lineTo', [3, 5]], ['closePath', []]]);
  assert.deepEqual(parsePath('M0 0C1 1 2 2 3 0S5-2 6 0')[2], ['bezierCurveTo', [4, -2, 5, -2, 6, 0]]);
  assert.deepEqual(parsePath('M0 0Q1 1 2 0T4 0')[2], ['quadraticCurveTo', [3, -1, 4, 0]]);
  const [name, a] = parsePath('M10 0a10 10 0 0110 10')[1];
  assert.equal(name, 'ellipse'); near(a[0], 10, 1e-9); near(a[1], 10, 1e-9); near(a[5], -Math.PI / 2); near(a[6], 0); assert.equal(a[7], false);
  for (const bad of ['L1 1', 'M1', 'M0 0 X', 'M0 0 L 1 z 2']) assert.equal(parsePath(bad), null);
});

test('provenFont: three plain fonts that differ settle it; alike they settle nothing', () => {
  const plain = { monospace: 10, serif: 7, 'sans-serif': 8 };
  const width = (known) => (font, s) => { const names = font.slice(5).split(', ').map((n) => n.replaceAll('"', '')); return s.length * (known[names[0]] ?? plain[names.at(-1)]); };
  assert.equal(provenFont('Missing', width({})), false);
  assert.equal(provenFont('Inter', width({ Inter: 7.5 })), true);
  assert.equal(provenFont('Mono', width({ Mono: 10 })), true, 'as wide as one plain font, and not as the others');
  assert.equal(provenFont('ui-monospace', width({})), true);
  assert.equal(provenFont('Missing', () => 5), undefined);
});

test('good: a font that comes after the first frame counts as not there; without a ruler nothing is said', () => {
  let there = false;
  const r = mk({ fontLoaded: () => there }); r.ctx.font = '20px "Late"'; r.ctx.fillText('a', 0, 20); there = true; r.endFrame();
  assert.deepEqual(r.film().header.fonts, [{ family: 'Late', loaded: false }]);
  const q = mk(); q.ctx.font = '20px "Late", serif'; q.ctx.fillText('a', 0, 20); q.ctx.font = '20px serif'; q.ctx.fillText('a', 0, 20); q.endFrame();
  assert.deepEqual(q.film().header.fonts, [{ family: 'Late' }, { family: 'serif', loaded: true }]);
});

test('good: text uses measureText of the real context, and the family is noted', () => {
  const real = { font: '', measureText: () => ({ actualBoundingBoxLeft: 0, actualBoundingBoxRight: 90, actualBoundingBoxAscent: 30, actualBoundingBoxDescent: 8 }) };
  const r = mk({ ctx: real, fontLoaded: (f) => f !== 'Missing' }), c = r.ctx;
  c.font = 'bold 40px "Missing", serif'; c.fillStyle = '#fff'; c.fillText('Hello', 10, 50);
  const [o] = ops(r);
  assert.deepEqual(o.box, [10, 20, 90, 38]);
  assert.equal(o.inexact, undefined);
  assert.deepEqual(o.text, { string: 'Hello', px: 40, family: 'Missing', weight: 700 });
  assert.deepEqual(r.film().header.fonts, [{ family: 'Missing', loaded: false }]);
});

test('good: text wider than its maxWidth is squeezed toward its anchor; no room, no text', () => {
  const real = { font: '', measureText: () => ({ width: 100, actualBoundingBoxLeft: 50, actualBoundingBoxRight: 50, actualBoundingBoxAscent: 30, actualBoundingBoxDescent: 8 }) };
  const r = mk({ ctx: real }), c = r.ctx;
  c.font = '40px serif'; c.fillText('Hello', 200, 50, 60); c.fillText('Hello', 200, 50, 300); c.fillText('Hello', 200, 50, 0);
  assert.deepEqual(ops(r).map((o) => o.box), [[170, 20, 60, 38], [150, 20, 100, 38]]);
});

test('bad: text without measureText is an estimate and is marked inexact, never presented as exact', () => {
  const r = mk(), c = r.ctx;
  c.font = '20px Inter'; c.fillText('abcd', 0, 40);
  const [o] = ops(r);
  assert.equal(o.inexact, true);
  assert.ok(r.film().header.ext.recorder_notes[0].includes('estimated'));
});

test('good: linear gradient is moved to frame pixels by the transform at fill time; radial gives a range', () => {
  const r = mk(), c = r.ctx;
  c.translate(10, 0);
  const g = c.createLinearGradient(0, 0, 100, 0); g.addColorStop(1, '#000'); g.addColorStop(0, '#fff');
  c.fillStyle = g; c.fillRect(0, 0, 100, 10);
  const q = c.createRadialGradient(0, 0, 0, 0, 0, 5); q.addColorStop(0, 'rgba(10,20,30,0.5)'); q.addColorStop(1, '#ffffff');
  c.fillStyle = q; c.fillRect(0, 0, 5, 5);
  const [a, b] = ops(r);
  assert.deepEqual(a.paint, { linear: [10, 0, 110, 0], stops: [[0, [255, 255, 255, 1]], [1, [0, 0, 0, 1]]] });
  assert.deepEqual(b.paint, { range: [[10, 20, 30, 0], [255, 255, 255, 1]] });
});

test('good: a pattern or an unreadable colour leaves the paint out (unknown), it is not guessed', () => {
  const r = mk(), c = r.ctx;
  c.fillStyle = 'oklch(0.5 0.2 30)'; c.fillRect(0, 0, 1, 1);
  assert.equal(ops(r)[0].paint, undefined);
});

test('good: blend mode, filter, shadow and dash are marked', () => {
  const r = mk(), c = r.ctx;
  c.globalCompositeOperation = 'multiply'; c.fillRect(0, 0, 1, 1); c.globalCompositeOperation = 'source-over';
  c.filter = 'blur(2px)'; c.fillRect(0, 0, 1, 1); c.filter = 'none';
  c.shadowBlur = 4; c.shadowColor = 'rgba(0,0,0,0.5)'; c.fillText('x', 0, 10); c.fillRect(0, 0, 1, 1);
  const o = ops(r);
  assert.equal(o[0].blend, 'multiply'); assert.equal(o[1].inexact, true);
  assert.equal(o[2].text.halo, true); assert.equal(o[3].inexact, true);
});

test('good: a full clearRect empties the frame; a partial one marks what it touches', () => {
  const r = mk(), c = r.ctx;
  c.fillRect(0, 0, 10, 10); c.clearRect(0, 0, 200, 100); c.fillRect(0, 0, 10, 10); c.fillRect(100, 0, 10, 10); c.clearRect(0, 0, 5, 5);
  const o = ops(r);
  assert.equal(o.length, 2); assert.equal(o[0].inexact, true); assert.equal(o[1].inexact, undefined);
});

test('good: strokeRect grows the box by half the line width, miter corners by sqrt 2', () => {
  const r = mk(), c = r.ctx;
  c.lineWidth = 10; c.strokeRect(50, 20, 40, 30);
  const [o] = ops(r);
  near(o.width, 10);
  near(o.box[0], 50 - 5 * Math.SQRT2, 1e-9); near(o.box[2], 40 + 10 * Math.SQRT2, 1e-9);
  assert.equal(o.rings[0].length, 5);
});

test('good: a stroke under uneven scale grows its box by the larger stretch and says inexact; an offset shadow with no blur is marked', () => {
  const r = mk(), c = r.ctx;
  c.save(); c.scale(4, 1); c.lineWidth = 2; c.strokeRect(10, 10, 5, 5); c.restore();
  c.shadowOffsetX = 3; c.shadowColor = 'rgba(0,0,0,0.5)'; c.fillRect(0, 0, 1, 1);
  const [a, b] = ops(r);
  near(a.box[0], 40 - 4 * Math.SQRT2, 1e-9); // half of 2 px line width, stretched four times in x, at a miter corner
  assert.equal(a.inexact, true); assert.equal(b.inexact, true);
});

test('property: flattened arcs and beziers stay within 0.25 px of the true curve (200 random each)', () => {
  let seed = 12345; const rnd = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296);
  for (let i = 0; i < 200; i++) {
    const rad = 1 + rnd() * 300, a0 = rnd() * 6, span = 0.1 + rnd() * 6, sc = 0.2 + rnd() * 3;
    const r = mk(), c = r.ctx; c.scale(sc, sc); c.beginPath(); c.arc(0, 0, rad, a0, a0 + span); c.stroke();
    const pts = ops(r)[0].rings[0];
    let worst = 0;
    for (let k = 0; k + 1 < pts.length; k++) { // the middle of each chord is the worst point of a convex arc
      const mx = (pts[k][0] + pts[k + 1][0]) / 2, my = (pts[k][1] + pts[k + 1][1]) / 2;
      worst = Math.max(worst, Math.abs(Math.hypot(mx, my) - rad * sc));
    }
    assert.ok(worst <= 0.25 + 1e-9, 'arc r=' + rad + ' scale=' + sc + ' worst=' + worst);
  }
  for (let i = 0; i < 200; i++) {
    const p = Array.from({ length: 8 }, () => rnd() * 400);
    const r = mk(), c = r.ctx; c.beginPath(); c.moveTo(p[0], p[1]); c.bezierCurveTo(p[2], p[3], p[4], p[5], p[6], p[7]); c.stroke();
    const pts = ops(r)[0].rings[0];
    let worst = 0;
    for (let k = 0; k <= 2000; k++) { // distance of a dense curve point to the polyline
      const t = k / 2000, u = 1 - t;
      const x = u ** 3 * p[0] + 3 * u * u * t * p[2] + 3 * u * t * t * p[4] + t ** 3 * p[6];
      const y = u ** 3 * p[1] + 3 * u * u * t * p[3] + 3 * u * t * t * p[5] + t ** 3 * p[7];
      let best = Infinity;
      for (let j = 0; j + 1 < pts.length; j++) {
        const [ax, ay] = pts[j], [bx, by] = pts[j + 1], dx = bx - ax, dy = by - ay, l2 = dx * dx + dy * dy || 1;
        const s = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / l2));
        best = Math.min(best, Math.hypot(x - ax - s * dx, y - ay - s * dy));
      }
      worst = Math.max(worst, best);
    }
    assert.ok(worst <= 0.25 + 1e-6, 'bezier ' + p + ' worst=' + worst);
  }
});

test('good: calls reach the real context, gradients are unwrapped for it', () => {
  const log = [];
  const real = { reset() { log.push('reset'); }, fillRect(...a) { log.push(['fillRect', ...a]); }, createLinearGradient() { return { addColorStop() { log.push('stop'); }, tag: 'real' }; }, set fillStyle(v) { log.push(['fillStyle', v.tag || v]); } };
  const r = mk({ ctx: real }), c = r.ctx;
  const g = c.createLinearGradient(0, 0, 1, 0); g.addColorStop(0, '#fff'); c.fillStyle = g; c.fillStyle = '#123456'; c.fillRect(1, 2, 3, 4);
  assert.deepEqual(log, ['reset', 'stop', ['fillStyle', 'real'], ['fillStyle', '#123456'], ['fillRect', 1, 2, 3, 4]]);
});

test('good: record() makes one sample per frame at k / fps; the film text is JSON Lines with a matching end', async () => {
  const r = new Canvas2DRecorder({ size: [100, 100], fps: 10, duration: 0.5 });
  await r.record((c, t) => { r.tag('box'); c.fillRect(t * 100, 0, 10, 10); });
  const lines = r.film().toJSONL().trim().split('\n').map((l) => JSON.parse(l));
  assert.equal(lines[0].type, 'header'); assert.equal(lines[0].sampling, 'frames');
  assert.equal(lines.at(-1).samples, 5); assert.equal(lines.length, 7);
  assert.deepEqual(lines[3].ops[0].box, [20, 0, 10, 10]);
});

test('good: a draw call outside a frame is an error that says what to do', () => {
  const r = new Canvas2DRecorder({ size: [10, 10], fps: 10, duration: 1 });
  assert.throws(() => r.ctx.fillRect(0, 0, 1, 1), /outside a frame/);
});

test('parseColor and parseFont', () => {
  assert.deepEqual(parseColor('#abc'), [170, 187, 204, 1]);
  assert.deepEqual(parseColor('rgb(255 0 0 / 50%)'), [255, 0, 0, 0.5]);
  assert.deepEqual(parseColor('hsl(120, 100%, 50%)'), [0, 255, 0, 1]);
  assert.equal(parseColor('url(x)'), null);
  assert.deepEqual(parseFont('italic 600 2em/1.2 "Inter Tight", sans-serif'), { px: 32, weight: 600, family: 'Inter Tight' });
  assert.equal(parseFont('big serif'), null);
});

test('bad: a number that is not finite is refused with the name of the call and its second', () => {
  const draw = (f) => { const r = mk(); r.endFrame(); r.beginFrame(0.05); f(r.ctx, r); r.endFrame(); return r; };
  const eye = draw((c, r) => { r.tag('eye'); c.beginPath(); c.ellipse(NaN, 5, 3, 3, 0, 0, 7); c.fill(); });
  assert.throws(() => eye.film().toJSONL(), /not finite.*ellipse\(\) was given NaN \(first at 0\.05 s, drawing eye\)/);
  assert.throws(() => draw((c) => { c.globalAlpha = 0 / 0; c.fillRect(0, 0, 5, 5); }).film().toJSONL(), /globalAlpha was given NaN/);
  assert.throws(() => draw((c) => { c.translate(1 / 0, 0); c.fillRect(0, 0, 5, 5); }).film().toJSONL(), /translate\(\) was given Infinity/);
});

test('good: a bad number that spoils no operation is a note, and a film without one has none', () => {
  const run = (f) => { const r = mk(); f(r.ctx); r.endFrame(); return JSON.parse(r.film().toJSONL().split('\n')[0]).ext?.recorder_notes || []; };
  assert.match(run((c) => { c.beginPath(); c.moveTo(NaN, 1); c.beginPath(); c.fillRect(0, 0, 5, 5); })[0], /moveTo\(\) was given NaN.*a browser leaves it out/);
  assert.match(run((c) => { c.fillStyle = 'rgba(NaN, 0, 0, 1)'; c.fillRect(0, 0, 5, 5); })[0], /fillStyle was given "rgba\(NaN/);
  assert.deepEqual(run((c) => { c.font = '12px serif'; c.fillStyle = '#123456'; c.fillRect(0, 0, 5, 5); c.setTransform(1, 0, 0, 1, 0, 0); }), []);
  // a text may hold the word
  assert.ok(!run((c) => { c.font = '12px serif'; c.fillText('NaN', 5, 20); }).some((n) => /was given/.test(n)));
});
