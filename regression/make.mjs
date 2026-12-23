// Records the films of the regression set again, from scenes2d.mjs and scenes3d.mjs.
//
//   node regression/make.mjs 2d            in Node, with a made-up ruler for the widths of letters: no font, no browser
//   node regression/make.mjs 3d            in a browser; set VIDEO2PROOF_THREE to a three.module.js with its examples beside it
//
// The films go to regression/films/2d and 3d, or to the folder named last. The expected verdicts are in regression/expected.txt.
import { writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url)), JS = join(HERE, '..', 'recorders', 'js');
const FPS = 10; // enough for these moves, and the films stay small

/** Widths of letters in shares of the size, close to those of a common sans-serif. */
const WIDE = [[/[iljI.,:;|'!“ ]/, 0.32], [/[mwMW%@]/, 0.95], [/[A-Z&$#]/, 0.72], [/[frt()/-]/, 0.42]];
const KNOWN = { 'Sample Sans': 1.08, 'Sample Serif': 1.03, 'Sample Mono': 1.01, 'sans-serif': 1, serif: 0.94, monospace: 1.05 };
/** measureText as a browser has it, from the table above. */
class Ruler {
  constructor() { this.reset(); }
  reset() { this.font = '10px sans-serif'; this.textAlign = 'start'; }
  measureText(s) {
    const px = Number(/([\d.]+)px/.exec(this.font)[1]), names = this.font.slice(this.font.indexOf('px') + 2).split(',').map((n) => n.trim().replace(/^"|"$/g, ''));
    const k = KNOWN[names.find((n) => n in KNOWN)] ?? 1, letters = [...String(s)];
    const width = letters.reduce((w, c) => w + (WIDE.find(([r]) => r.test(c))?.[1] ?? 0.6), 0) * px * k;
    const high = letters.some((c) => /[A-Zbdfhklt0-9“%$#&/]/.test(c)), low = letters.some((c) => /[gjpqy,;@$/]/.test(c)), none = letters.every((c) => c === ' ');
    const at = this.textAlign === 'center' ? 0.5 : this.textAlign === 'right' || this.textAlign === 'end' ? 1 : 0;
    return { width, actualBoundingBoxLeft: width * at, actualBoundingBoxRight: width * (1 - at), actualBoundingBoxAscent: none ? 0 : px * (high ? 0.74 : 0.56), actualBoundingBoxDescent: none ? 0 : px * (low ? 0.22 : 0.01) };
  }
}

/** The 2D films as [file name, text]. */
export async function films2d() {
  // what a browser has and Node has not
  if (!globalThis.Path2D) {
    globalThis.Path2D = class Path2D {};
    for (const n of ['moveTo', 'lineTo', 'rect', 'roundRect', 'arc', 'ellipse', 'arcTo', 'quadraticCurveTo', 'bezierCurveTo', 'closePath', 'addPath']) globalThis.Path2D.prototype[n] = () => {};
  }
  globalThis.ImageData ??= class ImageData { constructor(w, h) { Object.assign(this, { width: w, height: h, data: new Uint8ClampedArray(4 * w * h) }); } };
  const { Canvas2DRecorder } = await import('../recorders/js/canvas2d.mjs');
  const { good, bad } = await import('./scenes2d.mjs');
  const out = [];
  for (const [name, f] of [...Object.entries(good).map(([n, f]) => ['good-' + n, f]), ...Object.entries(bad).map(([n, f]) => [n.replace('b_', 'bad-'), f])]) {
    const rec = new Canvas2DRecorder({ size: f.size, fps: FPS, duration: f.dur, ctx: new Ruler() });
    const S = { size: f.size, pic: { width: 64, height: 64 }, rec, tag: (id) => rec.tag(id) };
    await rec.record((c, t) => f.draw(c, t, S.tag, S));
    const film = rec.film();
    if (f.intent) film.intent(f.intent);
    out.push([name + '.jsonl', film.toJSONL()]);
  }
  return out;
}

/** The 3D films as [file name, text], or null without a browser or three.js. */
export async function films3d() {
  const { findBrowser, withPage } = await import('../recorders/js/test/browser.mjs');
  const three = process.env.VIDEO2PROOF_THREE, browser = findBrowser();
  if (!three || !browser) return null;
  const root = join(dirname(three), '..');
  return withPage(browser, { '/js/': JS, '/set/': HERE, '/three/': root }, async (run) => {
    await run((lib) => {
      const s = document.createElement('script'); s.type = 'importmap';
      s.textContent = JSON.stringify({ imports: { three: '/three/build/' + lib, 'three/addons/': '/three/examples/jsm/' } }); document.head.append(s);
    }, basename(three));
    const names = await run(async () => { const m = await import('/set/scenes3d.mjs'); return ['good', 'bad'].flatMap((k) => Object.keys(m[k]).map((n) => [k, n])); });
    const out = [];
    for (const [kind, name] of names) {
      const text = await run(async ({ kind, name, base }) => {
        const T = await import('three'), m = await import('/set/scenes3d.mjs'), { ThreeRecorder } = await import('/js/three.mjs');
        m.use(T, { ...(await import('three/addons/objects/Reflector.js')), ...(await import('three/addons/environments/RoomEnvironment.js')) });
        const f = m[kind][name], canvas = document.createElement('canvas'); canvas.width = 320; canvas.height = 180;
        const renderer = new T.WebGLRenderer({ canvas }), fps = f.fps || base; renderer.setSize(320, 180, false);
        const w = await f.make(renderer);
        const rec = new ThreeRecorder({ scene: w.s, camera: w.cam, size: [1920, 1080], fps, duration: f.dur, solids: f.solids, limits: f.limits, header: f.hdr || {}, renderer });
        if (!w.cam.parent) w.s.add(w.cam);
        for (let k = 0; k < Math.ceil(fps * f.dur - 1e-9); k++) { w.seek(k / fps, k, rec); if (k === 0) renderer.render(w.s, rec.camera); rec.capture(k / fps); }
        const film = rec.film(), rig = film.defs.find((d) => d.type === 'rig')?.id, intent = { ...(f.intent || {}) };
        if (f.contacts) intent.contacts = f.contacts(rig);
        if (Object.keys(intent).length) film.intent(intent);
        renderer.dispose();
        return film.toJSONL();
      }, { kind, name, base: FPS });
      out.push([(kind === 'good' ? 'good-' + name : name.replace('b_', 'bad-')) + '.jsonl', text]);
    }
    return out;
  });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [, , kind, to] = process.argv;
  if (kind !== '2d' && kind !== '3d') { console.error('say 2d or 3d'); process.exit(2); }
  const films = kind === '2d' ? await films2d() : await films3d();
  if (!films) { console.error('the 3D films need a browser, and VIDEO2PROOF_THREE set to a three.module.js'); process.exit(2); }
  for (const [name, text] of films) writeFileSync(join(to || join(HERE, 'films', kind), name), text);
  console.log(films.length + ' films written');
}
