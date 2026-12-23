// The canvas and three.js recorders in a real browser: the boxes that they write against the pixels that the page shows.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { findBrowser, withPage } from './browser.mjs';

const JS = join(dirname(fileURLToPath(import.meta.url)), '..');
const BROWSER = findBrowser(), THREE = process.env.VIDEO2PROOF_THREE, BIN = process.env.VIDEO2PROOF_BIN;
const noBrowser = 'no browser found: install Chromium, Chrome or Edge, or set VIDEO2PROOF_BROWSER to one';
const has = (p) => spawnSync(p, ['-version'], { stdio: 'ignore' }).status === 0;

/** How far the box [x, y, w, h] stands out of the pixels [x0, y0, x1, y1] on each side; below 0: ink outside of the box. */
const out = ([x, y, w, h], [x0, y0, x1, y1]) => [x0 - x, y0 - y, x + w - x1, y + h - y1];
const inside = (b, c) => { if (!c) return b; const x = Math.max(b[0], c[0]), y = Math.max(b[1], c[1]); return [x, y, Math.min(b[0] + b[2], c[0] + c[2]) - x, Math.min(b[1] + b[3], c[1] + c[3]) - y]; };
const check = (film, name) => {
  if (!BIN) return null;
  const dir = mkdtempSync(join(tmpdir(), 'film-page-')), f = join(dir, name + '.jsonl');
  writeFileSync(f, film);
  const r = spawnSync(BIN, ['check', f, '--format', 'json'], { encoding: 'utf8' });
  rmSync(dir, { recursive: true, force: true });
  assert.ok(r.status === 0 || r.status === 1, r.stderr);
  return Object.fromEntries(JSON.parse(r.stdout).checks.map((c) => [c.id, c]));
};

test('canvas 2D in a browser: the boxes hold the pixels of every shape and text', { skip: !BROWSER && noBrowser }, async () => {
  const pages = await withPage(BROWSER, { '/js/': JS }, (run) => run(async () => {
    const { Canvas2DRecorder } = await import('/js/canvas2d.mjs');
    // each thing has a colour of its own out of full channels, so its pixels are known by which channels are lit
    const R = '#ff0000', G = '#00ff00', B = '#0000ff', Y = '#ffff00', M = '#ff00ff', C = '#00ffff', W = '#ffffff';
    const pages = {
      moving(c, t, tag) {
        tag('title', R); c.font = 'bold 40px sans-serif'; c.fillText('Leaves at nine', 30 + 90 * t, 70);
        tag('turned', G); c.save(); c.translate(480, 90 + 20 * t); c.rotate(0.3 + 0.2 * t); c.scale(1.3, 1.3); c.font = '24px serif'; c.fillText('Platform four', 0, 0); c.restore();
        tag('middle', B); c.font = 'italic 36px serif'; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText('jogging gyms', 250, 190); c.textAlign = 'start'; c.textBaseline = 'alphabetic';
        tag('box', Y); c.fillRect(40.5 + 60 * t, 260.25, 120, 60.5);
        tag('frame', M); c.save(); c.translate(400, 330); c.rotate(0.5 * t + 0.2); c.lineWidth = 9; c.strokeRect(-60, -35, 120, 70); c.restore();
        tag('dot', C); c.save(); c.scale(2, 1); c.beginPath(); c.arc(300 + 10 * t, 420, 30.3, 0, 7); c.fill(); c.restore();
        tag('cut', W); c.save(); c.beginPath(); c.rect(60, 430, 100, 80); c.clip(); c.fillRect(20 + 90 * t, 460, 100, 100); c.restore();
      },
      kinds(c, t, tag) {
        tag('spaced', R); c.font = '30px sans-serif'; c.letterSpacing = '8px'; c.fillText('Next stop', 40, 60); c.letterSpacing = '0px';
        tag('right', G); c.textAlign = 'right'; c.textBaseline = 'top'; c.fillText('Seats', 760, 30 + 9 * t); c.textAlign = 'start'; c.textBaseline = 'alphabetic';
        tag('narrow', B); c.fillText('Tickets on board, please', 40, 150, 180);
        tag('curve', Y); c.lineWidth = 12; c.lineCap = 'square'; c.beginPath(); c.moveTo(60, 230); c.bezierCurveTo(120, 160 + 50 * t, 260, 380, 330, 220); c.stroke(); c.lineCap = 'butt';
        tag('card', M); c.beginPath(); c.roundRect(420, 160, 200, 90 + 40 * t, 24); c.fill();
        tag('spike', C); c.lineWidth = 10; c.beginPath(); c.moveTo(80, 500); c.lineTo(150, 380); c.lineTo(220, 500); c.stroke();
        tag('picture', W); c.drawImage(pic, 450 + 30 * t, 380.5, 130, 70);
      },
    };
    const pic = new OffscreenCanvas(8, 8), pc = pic.getContext('2d'); pc.fillStyle = W; pc.fillRect(0, 0, 8, 8);
    const done = {};
    for (const [name, draw] of Object.entries(pages)) {
      const canvas = document.createElement('canvas'); canvas.width = 800; canvas.height = 600;
      const real = canvas.getContext('2d', { willReadFrequently: true });
      const rec = new Canvas2DRecorder({ size: [800, 600], fps: 5, duration: 1, ctx: real, header: { background: [0, 0, 0, 1] } });
      const ink = [];
      await rec.record((c, t) => {
        real.reset(); real.fillStyle = '#000'; real.fillRect(0, 0, 800, 600);
        const colours = {};
        draw(c, t, (id, colour) => { colours[id] = colour; rec.tag(id); c.fillStyle = colour; c.strokeStyle = colour; });
        const d = real.getImageData(0, 0, 800, 600).data, seen = {};
        const key = (r, g, b) => (r ? 4 : 0) + (g ? 2 : 0) + (b ? 1 : 0);
        for (let i = 0; i < d.length; i += 4) {
          const k = key(d[i] > 24, d[i + 1] > 24, d[i + 2] > 24); if (!k) continue;
          const x = (i / 4) % 800, y = Math.floor(i / 3200), s = (seen[k] ??= [x, y, x + 1, y + 1]);
          s[0] = Math.min(s[0], x); s[1] = Math.min(s[1], y); s[2] = Math.max(s[2], x + 1); s[3] = Math.max(s[3], y + 1);
        }
        ink.push(Object.fromEntries(Object.entries(colours).map(([id, h]) => [id, seen[key(+('0x' + h.slice(1, 3)), +('0x' + h.slice(3, 5)), +('0x' + h.slice(5, 7)))]])));
      });
      done[name] = { film: rec.film().toJSONL(), ink };
    }
    return done;
  }));
  const wrong = [];
  for (const [name, { film, ink }] of Object.entries(pages)) {
    const samples = film.trim().split('\n').map((l) => JSON.parse(l)).filter((l) => l.type === 'sample');
    assert.equal(samples.length, 5);
    samples.forEach((s, k) => {
      const ids = Object.keys(ink[k]);
      assert.equal(ids.length, 7);
      for (const id of ids) {
        const op = s.ops.find((o) => o.id === id);
        assert.ok(op && ink[k][id], `${name} ${id}: recorded and painted`);
        const gap = out(inside(op.box, op.clip), ink[k][id]);
        // a box may stand out by less than a pixel, and by the slack that a box round turned ink or a mitre needs
        const loose = { text: 3, stroke: op.rings ? 9 : 1.5 }[op.kind] ?? 1.5, turned = op.kind === 'text' && op.rings ? 9 : 0;
        if (Math.min(...gap) < -1.5 || Math.max(...gap) > loose + turned) wrong.push(`${name} ${id} frame ${k}: ${gap.map((v) => v.toFixed(2))}${op.inexact ? ' inexact' : ''}`);
        if (process.env.VIDEO2PROOF_SHOW && k === 2) console.log(name, id, gap.map((v) => v.toFixed(2)).join(' '), op.inexact ? 'inexact' : '');
      }
    });
    const r = check(film, name);
    if (r) assert.notEqual(r['text.contrast'].verdict, 'SKIP');
  }
  assert.deepEqual(wrong, []);
});

test('canvas 2D in a browser: Path2D, arcTo and SVG arcs have the shape that the browser gives them; fonts are measured', { skip: !BROWSER && noBrowser }, async () => {
  const got = await withPage(BROWSER, { '/js/': JS }, (run) => run(async () => {
    const early = new Path2D('M0 0h9v9z');
    const { Canvas2DRecorder } = await import('/js/canvas2d.mjs');
    const canvas = document.createElement('canvas'); canvas.width = 600; canvas.height = 600;
    const real = canvas.getContext('2d'), rec = new Canvas2DRecorder({ size: [600, 600], fps: 1, duration: 1, ctx: real });
    let seed = 7; const rnd = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296), n = () => Math.round(rnd() * 6000) / 10;
    const make = [
      () => 'M' + n() + ' ' + n() + Array.from({ length: 5 }, () => { const k = Math.floor(rnd() * 9), p = (c) => Array.from({ length: c }, n).join(' '); const r = () => (rnd() * 400 - 200).toFixed(1); return ['L' + p(2), 'H' + n(), 'v' + r(), 'C' + p(6), 'S' + p(4), 'Q' + p(4), 'T' + p(2), 'a' + (20 + rnd() * 200).toFixed(1) + ' ' + (20 + rnd() * 200).toFixed(1) + ' ' + r() + ' ' + (rnd() < 0.5 ? 1 : 0) + (rnd() < 0.5 ? 1 : 0) + r() + ' ' + r(), 'zm' + r() + ' ' + r()][k]; }).join(''),
      () => { const p = new Path2D(); p.moveTo(n(), n()); for (let i = 0; i < 4; i++) p.arcTo(n(), n(), n(), n(), 5 + rnd() * 80); p.ellipse(n(), n(), 60, 20 + rnd() * 90, rnd() * 3, rnd() * 6, rnd() * 6, rnd() < 0.5); return p; },
      () => { const p = new Path2D(new Path2D('M10 10 200 40 90 160z')); p.addPath(new Path2D('M0 0h50v60h-50z'), new DOMMatrix([1 + rnd(), 0.3, -0.4, 1, n() / 3, n() / 3])); p.roundRect(n() / 2, n() / 2, 200, 150, [40, 10]); return p; },
    ];
    let points = 0, wrong = [], skipped = 0;
    rec.beginFrame(0);
    for (let i = 0; i < 300; i++) {
      const d = make[i % 3](), p = typeof d === 'string' ? new Path2D(d) : d, rule = rnd() < 0.5 ? 'evenodd' : 'nonzero';
      rec.ops.length = 0; rec.ctx.fill(p, rule);
      const op = rec.ops[0]; if (!op || op.inexact) { wrong.push([i, 'not recorded', String(d)]); continue; }
      const rings = op.rings || [[[op.box[0], op.box[1]], [op.box[0] + op.box[2], op.box[1]], [op.box[0] + op.box[2], op.box[1] + op.box[3]], [op.box[0], op.box[1] + op.box[3]]]];
      for (let k = 0; k < 60; k++) {
        const x = n(), y = n(); let near = Infinity, turns = 0, cross = 0;
        for (const r of rings) r.forEach(([ax, ay], j) => {
          const [bx, by] = r[(j + 1) % r.length], dx = bx - ax, dy = by - ay, s = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)));
          near = Math.min(near, Math.hypot(x - ax - s * dx, y - ay - s * dy));
          if ((ay <= y) !== (by <= y) && ax + ((y - ay) / dy) * dx > x) { turns += dy > 0 ? 1 : -1; cross++; }
        });
        if (near < 0.75) { skipped++; continue; }
        points++;
        if (real.isPointInPath(p, x, y, rule) !== (rule === 'evenodd' ? cross % 2 === 1 : turns !== 0)) wrong.push([i, x, y, String(d)]);
      }
    }
    rec.ops.length = 0; rec.ctx.fill(early);
    const unknown = rec.ops[0];
    for (const f of ['"No Such Font 77"', 'sans-serif', 'system-ui']) { rec.ctx.font = '700 40px ' + f + ', serif'; rec.ctx.fillText('Leaves', 50, 50); }
    rec.endFrame();
    return { points, skipped, wrong: wrong.slice(0, 5), unknown, fonts: rec.film().header.fonts };
  }));
  assert.deepEqual(got.wrong, []);
  assert.ok(got.points > 15000 && got.skipped < 1500, JSON.stringify(got));
  assert.deepEqual([got.unknown.box, got.unknown.inexact], [[0, 0, 600, 600], true]);
  assert.deepEqual(got.fonts, [{ family: 'No Such Font 77', loaded: false }, { family: 'sans-serif', loaded: true }, { family: 'system-ui', loaded: true }]);
});

test('the example page gives its film, and the film is clean', { skip: !BROWSER && noBrowser }, async () => {
  const text = await withPage(BROWSER, { '/examples/': join(JS, '..', '..', 'examples'), '/recorders/': join(JS, '..') }, (run) => run(async () => {
    const f = document.createElement('iframe');
    f.src = '/examples/canvas2d/page.html';
    await new Promise((ok) => { f.onload = ok; document.body.append(f); });
    return f.contentWindow.film();
  }));
  const lines = text.trim().split('\n').map((l) => JSON.parse(l));
  assert.equal(lines[0].type, 'header');
  assert.equal(lines.filter((l) => l.type === 'sample').length, 90);
  const r = check(text, 'page');
  if (r) {
    for (const c of Object.values(r)) assert.deepEqual([c.findings.filter((f) => f.level === 'FAIL'), c.unsure], [[], []], c.id);
    for (const id of ['box.contact', 'box.frame', 'text.contrast', 'text.font']) assert.equal(r[id].verdict, 'PASS', id);
  }
});

test('three.js in a browser: boxes, textures, a playing video and own light', { skip: (!BROWSER && noBrowser) || (!THREE && 'set VIDEO2PROOF_THREE to a three.module.js') }, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'film-video-'));
  try {
    const made = has('ffmpeg') && spawnSync('ffmpeg', ['-loglevel', 'error', '-f', 'lavfi', '-i', 'testsrc=size=160x96:rate=10:duration=3', '-c:v', 'libvpx', '-b:v', '400k', join(dir, 'clip.webm')], { encoding: 'utf8' }).status === 0;
    if (!made) t.diagnostic('no ffmpeg with libvpx: the video texture is left out');
    const got = await withPage(BROWSER, { '/js/': JS, '/three/': dirname(THREE), '/clip/': dir }, (run) => run(async ({ lib, video }) => {
      const T = await import('/three/' + lib), { ThreeRecorder } = await import('/js/three.mjs');
      const [w, h] = [640, 360];
      const renderer = new T.WebGLRenderer({ preserveDrawingBuffer: true, alpha: true }); renderer.setSize(w, h, false); renderer.setClearColor(0, 0);
      const scene = new T.Scene(), camera = new T.PerspectiveCamera(50, w / h, 0.1, 100); camera.position.set(0, 0, 9);
      const paint = (f) => { const c = document.createElement('canvas'); c.width = c.height = 64; f(c.getContext('2d')); return new T.CanvasTexture(c); };
      const plain = (s) => paint((c) => { c.fillStyle = s; c.fillRect(0, 0, 64, 64); });
      const env = plain('#88aaff'); env.mapping = T.EquirectangularReflectionMapping;
      const put = (name, geo, mat, x, y) => { const m = new T.Mesh(geo, mat); m.name = name; m.position.set(x, y, 0); scene.add(m); return m; };
      const ball = put('shiny', new T.BoxGeometry(1.6, 1.6, 1.6), new T.MeshStandardMaterial({ color: 0xffffff, envMap: env, metalness: 0.5, roughness: 0.4 }), -3.5, 1.5);
      const baked = new T.PlaneGeometry(2, 1.4); baked.setAttribute('uv1', baked.attributes.uv.clone());
      const light = plain('#ffcc88'); light.channel = 1;
      put('baked', baked, new T.MeshStandardMaterial({ color: 0xffffff, lightMap: light, lightMapIntensity: 3 }), 0, 1.6);
      const leaves = paint((c) => { c.fillStyle = '#3c9a3c'; c.beginPath(); c.arc(20, 20, 12, 0, 7); c.arc(44, 44, 12, 0, 7); c.fill(); });
      put('leaves', new T.PlaneGeometry(2, 2), new T.MeshStandardMaterial({ map: leaves, alphaTest: 0.5, side: T.DoubleSide }), 3.2, 1.3);
      let v = null;
      if (video) {
        v = document.createElement('video'); v.src = '/clip/clip.webm'; v.muted = true; v.loop = true;
        await v.play(); await new Promise((ok) => v.requestVideoFrameCallback(ok));
        put('screen', new T.PlaneGeometry(3.2, 1.92), new T.MeshBasicMaterial({ map: new T.VideoTexture(v) }), 0, -1.5);
      }
      const sun = new T.DirectionalLight(0xffffff, 2); sun.position.set(1, 2, 4); scene.add(sun);
      const gl = renderer.getContext(), px = new Uint8Array(w * h * 4);
      const read = () => { gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px); let b = null, sum = 0, n = 0; for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const i = (y * w + x) * 4; if (px[i + 3] < 8) continue; const r = h - 1 - y; b ??= [x, r, x + 1, r + 1]; b[0] = Math.min(b[0], x); b[1] = Math.min(b[1], r); b[2] = Math.max(b[2], x + 1); b[3] = Math.max(b[3], r + 1); sum += px[i] + px[i + 1] + px[i + 2]; n++; } return { box: b, mean: n ? sum / n / 3 : 0, sum }; };
      const rec = new ThreeRecorder({ scene, camera, renderer, size: [w, h], fps: 5, duration: 1, header: { depth_bits: 24 } });
      const ink = [], things = scene.children.filter((o) => o.isMesh);
      for (let k = 0; k < 5; k++) {
        // the first frame is taken while the video plays, the others at a time that is asked for
        if (v && k > 0) { v.pause(); await new Promise((ok) => { v.onseeked = ok; v.currentTime = 0.05 + k * 0.5; }); }
        ball.rotation.set(0.3 * k, 0.4 * k, 0); camera.position.x = 0.2 * k; camera.rotation.z = 0.04 * k; scene.updateMatrixWorld(); camera.updateMatrixWorld();
        rec.capture(k / 5);
        const row = {};
        for (const one of things) { things.forEach((o) => { o.visible = o === one; }); if (one.material.map?.isVideoTexture) one.material.map.needsUpdate = true; renderer.render(scene, camera); row[one.name] = read(); }
        things.forEach((o) => { o.visible = true; });
        // what gives its own light is not black when the lamp is out
        if (k === 0) { sun.visible = false; for (const n of ['shiny', 'baked', 'leaves']) { things.forEach((o) => { o.visible = o.name === n; }); renderer.render(scene, camera); row[n].dark = read().mean; } sun.visible = true; things.forEach((o) => { o.visible = true; }); }
        ink.push(row);
      }
      renderer.dispose();
      return { film: rec.film().toJSONL(), ink, gl: gl.getParameter(gl.VERSION) };
    }, { lib: basename(THREE), video: made }));
    const lines = got.film.trim().split('\n').map((l) => JSON.parse(l));
    const nodes = Object.fromEntries(lines.filter((l) => l.type === 'node').map((l) => [l.id, l]));
    const mats = Object.fromEntries(lines.filter((l) => l.type === 'material').map((l) => [l.id, l]));
    if (process.env.VIDEO2PROOF_SHOW) console.log(got.gl, JSON.stringify(nodes), JSON.stringify(mats), JSON.stringify(got.ink[0]));
    const mul = (m, [x, y, z, w]) => [0, 1, 2, 3].map((r) => m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r] * w);
    const now = {};
    lines.filter((l) => l.type === 'sample').forEach((s, k) => {
      for (const [id, n] of Object.entries(s.nodes)) now[id] = { ...now[id], ...n };
      for (const [id, ink] of Object.entries(got.ink[k])) {
        const [lo, hi] = nodes[id].bounds, m = now[id].world;
        const at = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => [i & 1 ? hi[0] : lo[0], i & 2 ? hi[1] : lo[1], i & 4 ? hi[2] : lo[2], 1])
          .map((p) => mul(s.camera.proj, mul(s.camera.view, mul(m, p)))).map(([x, y, , w]) => [(x / w / 2 + 0.5) * 640, (0.5 - y / w / 2) * 360]);
        const xs = at.map((p) => p[0]), ys = at.map((p) => p[1]), x = Math.min(...xs), y = Math.min(...ys);
        const gap = out([x, y, Math.max(...xs) - x, Math.max(...ys) - y], ink.box);
        if (process.env.VIDEO2PROOF_SHOW) console.log(id, k, gap.map((v) => v.toFixed(2)).join(' '), ink.mean.toFixed(1), ink.dark?.toFixed(1) ?? '');
        assert.ok(Math.min(...gap) > -1, `${id} frame ${k}: pixels outside of the box, ${gap}`);
        if (id !== 'leaves') assert.ok(Math.max(...gap) < 1.5, `${id} frame ${k}: the box is too large, ${gap}`);
        assert.ok(ink.mean > 20, `${id} frame ${k} is lit`);
      }
    });
    const of = (id) => mats[nodes[id].material];
    assert.ok(got.ink[0].shiny.dark > 5 && got.ink[0].baked.dark > 5 && got.ink[0].leaves.dark < 1, JSON.stringify(got.ink[0]));
    assert.deepEqual([!!of('shiny').own_light, !!of('baked').own_light, !!of('leaves').own_light], [true, true, false]);
    assert.equal(of('leaves').holes, true);
    if (made) assert.notEqual(got.ink[0].screen.sum, got.ink[4].screen.sum, 'the video goes on');
    const r = check(got.film, 'three');
    if (r) assert.deepEqual([r['texture.missing'].verdict, r['light.none'].verdict], ['PASS', 'PASS']);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
