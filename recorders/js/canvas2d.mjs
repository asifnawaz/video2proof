// Canvas 2D recorder. No dependencies, runs in a browser page or in Node.
//
//   const rec = new Canvas2DRecorder({ size: [1080, 1920], fps: 30, duration: 4, ctx: canvas.getContext('2d') });
//   await rec.record((ctx, t) => { rec.tag('title'); ctx.fillText('Hello', 90, 300); });
//   const jsonl = rec.film().toJSONL();
//
// rec.ctx is a stand-in for the real 2D context. Every call is forwarded to the real context (when you give one) and
// is also written down: transform, clip, global alpha, paint, path, text. Without a real context nothing is drawn and
// nothing is measured, so text boxes are estimates and marked inexact.
// Import this file before the page makes any Path2D: it puts a class of its own in the place of Path2D, whose objects are
// real ones that also remember their calls. A path from before that is a shape that nobody knows.
// What it does not do: read pixels of the canvas. Filters, blend modes, shadows, and clips by a path that cut a thing are
// marked, never guessed. A call that this file does not know is written down as something unknown over all that it may touch.
import { Film, NAME, frameCount } from './film.mjs';

const TOL = 0.25; // flattening tolerance in pixels

const NAMED = {
  black: [0, 0, 0], white: [255, 255, 255], red: [255, 0, 0], green: [0, 128, 0], blue: [0, 0, 255], yellow: [255, 255, 0],
  cyan: [0, 255, 255], aqua: [0, 255, 255], magenta: [255, 0, 255], fuchsia: [255, 0, 255], gray: [128, 128, 128], grey: [128, 128, 128],
  silver: [192, 192, 192], maroon: [128, 0, 0], olive: [128, 128, 0], lime: [0, 255, 0], teal: [0, 128, 128], navy: [0, 0, 128],
  purple: [128, 0, 128], orange: [255, 165, 0], pink: [255, 192, 203], brown: [165, 42, 42], gold: [255, 215, 0], transparent: [0, 0, 0, 0],
};

/** CSS colour string to [r,g,b,a] (rgb 0..255, a 0..1), or null when this recorder cannot read it (then the colour is unknown). */
export function parseColor(s) {
  if (typeof s !== 'string') return null;
  s = s.trim().toLowerCase();
  if (NAMED[s]) { const n = NAMED[s]; return [n[0], n[1], n[2], n.length > 3 ? n[3] : 1]; }
  let m = /^#([0-9a-f]{3,8})$/.exec(s);
  if (m) {
    let h = m[1];
    if (h.length === 3 || h.length === 4) h = [...h].map((c) => c + c).join('');
    if (h.length !== 6 && h.length !== 8) return null;
    const v = (i) => parseInt(h.slice(i, i + 2), 16);
    return [v(0), v(2), v(4), h.length === 8 ? Math.round((v(6) / 255) * 1e4) / 1e4 : 1];
  }
  m = /^(rgba?|hsla?)\(([^)]*)\)$/.exec(s);
  if (!m) return null;
  const parts = m[2].split(/[\s,\/]+/).filter(Boolean);
  if (parts.length < 3 || parts.length > 4) return null;
  const num = (p, scale) => (p.endsWith('%') ? (parseFloat(p) / 100) * scale : parseFloat(p));
  let a = parts.length === 4 ? num(parts[3], 1) : 1;
  let rgb;
  if (m[1].startsWith('rgb')) {
    rgb = parts.slice(0, 3).map((p) => num(p, 255));
  } else {
    const h = (((parseFloat(parts[0]) % 360) + 360) % 360) / 360;
    const l = parseFloat(parts[2]) / 100, sat = parseFloat(parts[1]) / 100; // saturation and lightness are written with %
    const q = l < 0.5 ? l * (1 + sat) : l + sat - l * sat, p = 2 * l - q;
    const f = (t) => { t = (t + 1) % 1; return t < 1 / 6 ? p + (q - p) * 6 * t : t < 0.5 ? q : t < 2 / 3 ? p + (q - p) * (2 / 3 - t) * 6 : p; };
    rgb = [f(h + 1 / 3) * 255, f(h) * 255, f(h - 1 / 3) * 255];
  }
  if (rgb.some((x) => !Number.isFinite(x)) || !Number.isFinite(a)) return null;
  rgb = rgb.map((x) => Math.min(255, Math.max(0, Math.round(x * 100) / 100)));
  return [...rgb, Math.min(1, Math.max(0, a))];
}

/** Parse a CSS font shorthand. em and rem count 16 px, pt counts 4/3 px. Returns null when no size is found. */
export function parseFont(font) {
  const m = /^(?:(?:italic|oblique|normal|small-caps)\s+)*(?:(bold|bolder|lighter|normal|\d{3})\s+)?(?:(?:italic|oblique|normal|small-caps)\s+)*(\d*\.?\d+)(px|pt|em|rem)(?:\s*\/\s*\S+)?\s+(.+)$/i.exec(String(font).trim());
  if (!m) return null;
  const unit = m[3].toLowerCase();
  const px = parseFloat(m[2]) * (unit === 'px' ? 1 : unit === 'pt' ? 4 / 3 : 16);
  const w = m[1] ? m[1].toLowerCase() : null;
  const weight = w === null || w === 'normal' ? 400 : w === 'bold' || w === 'bolder' ? 700 : w === 'lighter' ? 300 : Number(w);
  const family = m[4].split(',')[0].trim().replace(/^["']|["']$/g, '');
  return { px, weight, family };
}

const matMul = (m, n) => [
  m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1],
  m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3],
  m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5],
]; // [a,b,c,d,e,f]: x' = a x + c y + e, y' = b x + d y + f
const apply = (m, x, y) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
const scaleOf = (m) => Math.sqrt(Math.abs(m[0] * m[3] - m[1] * m[2]));
/** Largest stretch of the linear part of the transform (its biggest singular value): a bound for how far a line width reaches. */
const maxScale = (m) => {
  const p = m[0] * m[0] + m[1] * m[1], q = m[2] * m[2] + m[3] * m[3], r = m[0] * m[2] + m[1] * m[3];
  return Math.sqrt((p + q + Math.sqrt((p - q) * (p - q) + 4 * r * r)) / 2);
};
const axisAligned = (m) => (Math.abs(m[1]) < 1e-9 && Math.abs(m[2]) < 1e-9) || (Math.abs(m[0]) < 1e-9 && Math.abs(m[3]) < 1e-9);
const bboxOf = (pts) => {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const [x, y] of pts) { if (x < x0) x0 = x; if (y < y0) y0 = y; if (x > x1) x1 = x; if (y > y1) y1 = y; }
  return [x0, y0, x1, y1];
};
const toBox = (b) => [b[0], b[1], b[2] - b[0], b[3] - b[1]];

const DEFAULTS = () => ({
  m: [1, 0, 0, 1, 0, 0], alpha: 1, fill: '#000000', stroke: '#000000', lineWidth: 1, lineJoin: 'miter', lineCap: 'butt', miterLimit: 10,
  font: '10px sans-serif', textAlign: 'start', textBaseline: 'alphabetic', composite: 'source-over', filter: 'none',
  shadowBlur: 0, shadowColor: 'rgba(0, 0, 0, 0)', shadowOffsetX: 0, shadowOffsetY: 0, dash: [], clip: null, // clip: { box: [x0,y0,x1,y1], exact: bool }
});
const STATE_OF = {
  globalAlpha: 'alpha', fillStyle: 'fill', strokeStyle: 'stroke', lineWidth: 'lineWidth', lineJoin: 'lineJoin', lineCap: 'lineCap',
  miterLimit: 'miterLimit', font: 'font', textAlign: 'textAlign', textBaseline: 'textBaseline', globalCompositeOperation: 'composite',
  filter: 'filter', shadowBlur: 'shadowBlur', shadowColor: 'shadowColor', shadowOffsetX: 'shadowOffsetX', shadowOffsetY: 'shadowOffsetY',
};

// ---------- Path2D ----------
const PATH_CALLS = ['moveTo', 'lineTo', 'rect', 'roundRect', 'arc', 'ellipse', 'arcTo', 'quadraticCurveTo', 'bezierCurveTo', 'closePath'];
/** Path2D object -> its calls as [name, args], or null when they are not known. */
const LOGS = new WeakMap();
const isPath = (p) => !!p && typeof p === 'object' && !p.__flGradient;

/** SVG path data to path calls. null when it breaks the grammar. */
export function parsePath(d) {
  const token = /([MmLlHhVvCcSsQqTtAaZz])|([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)/y;
  const need = { M: 2, L: 2, H: 1, V: 1, C: 6, S: 4, Q: 4, T: 2, A: 7, Z: 0 };
  const out = [];
  let i = 0, cmd = null, x = 0, y = 0, sx = 0, sy = 0, last = null; // last: the control point that S and T mirror
  const blank = () => { while (i < d.length && /[\s,]/.test(d[i])) i++; };
  const number = (flag) => {
    blank();
    if (flag) { const c = d[i]; if (c !== '0' && c !== '1') return NaN; i++; return Number(c); } // the flags of an arc may stand without a space
    token.lastIndex = i; const m = token.exec(d);
    if (!m || m[2] === undefined) return NaN;
    i = token.lastIndex; return Number(m[2]);
  };
  for (blank(); i < d.length; blank()) {
    if (/[A-Za-z]/.test(d[i])) { cmd = d[i++]; if (!need[cmd.toUpperCase()] && cmd.toUpperCase() !== 'Z') return null; } else if (!cmd || cmd === 'Z' || cmd === 'z') return null;
    if (!out.length && cmd !== 'M' && cmd !== 'm') return null;
    const C = cmd.toUpperCase(), rel = cmd !== C, v = [];
    for (let k = 0; k < need[C]; k++) v.push(number(C === 'A' && (k === 3 || k === 4)));
    if (v.some((n) => !Number.isFinite(n))) return null;
    const px = (k) => v[k] + (rel ? x : 0), py = (k) => v[k] + (rel ? y : 0);
    let next = null;
    if (C === 'Z') { out.push(['closePath', []]); x = sx; y = sy; } else if (C === 'M') {
      x = px(0); y = py(1); sx = x; sy = y; out.push(['moveTo', [x, y]]); cmd = rel ? 'l' : 'L'; // more pairs are lines
    } else if (C === 'L' || C === 'H' || C === 'V') {
      const [a, b] = C === 'L' ? [px(0), py(1)] : C === 'H' ? [px(0), y] : [x, py(0)];
      x = a; y = b; out.push(['lineTo', [x, y]]);
    } else if (C === 'C' || C === 'S') {
      const c1 = C === 'C' ? [px(0), py(1)] : last && last.of === 'C' ? [2 * x - last.x, 2 * y - last.y] : [x, y], k = C === 'C' ? 2 : 0;
      const c2 = [px(k), py(k + 1)], p = [px(k + 2), py(k + 3)];
      out.push(['bezierCurveTo', [...c1, ...c2, ...p]]); next = { of: 'C', x: c2[0], y: c2[1] }; [x, y] = p;
    } else if (C === 'Q' || C === 'T') {
      const c1 = C === 'Q' ? [px(0), py(1)] : last && last.of === 'Q' ? [2 * x - last.x, 2 * y - last.y] : [x, y], k = C === 'Q' ? 2 : 0;
      const p = [px(k), py(k + 1)];
      out.push(['quadraticCurveTo', [...c1, ...p]]); next = { of: 'Q', x: c1[0], y: c1[1] }; [x, y] = p;
    } else {
      const p = [px(5), py(6)];
      out.push(svgArc(x, y, v, p[0], p[1])); [x, y] = p;
    }
    last = next;
  }
  return out;
}
/** An arc of SVG (two end points) as a call of ellipse (a middle and two angles), by SVG 2, appendix B.2.4. */
function svgArc(x0, y0, [a, b, turn, large, sweep], x, y) {
  let rx = Math.abs(a), ry = Math.abs(b);
  if (!rx || !ry || (x0 === x && y0 === y)) return ['lineTo', [x, y]];
  const f = (turn * Math.PI) / 180, c = Math.cos(f), s = Math.sin(f), dx = (x0 - x) / 2, dy = (y0 - y) / 2;
  const u = c * dx + s * dy, v = -s * dx + c * dy, l = (u * u) / (rx * rx) + (v * v) / (ry * ry);
  if (l > 1) { rx *= Math.sqrt(l); ry *= Math.sqrt(l); }
  const n = rx * rx * ry * ry - rx * rx * v * v - ry * ry * u * u, m = rx * rx * v * v + ry * ry * u * u;
  const k = (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, n / m)), p = (k * rx * v) / ry, q = (-k * ry * u) / rx;
  const at = (i, j) => Math.atan2((j - q) / ry, (i - p) / rx);
  return ['ellipse', [c * p - s * q + (x0 + x) / 2, s * p + c * q + (y0 + y) / 2, rx, ry, f, at(u, v), at(-u, -v), !sweep]];
}

/** Puts a class that remembers its calls in the place of Path2D. Done once, when this file is loaded in a browser. */
export function watchPaths(scope = globalThis) {
  const Native = scope.Path2D;
  if (typeof Native !== 'function' || Native.watched) return;
  class Path2D extends Native {
    constructor(from) {
      if (from === undefined) super(); else super(from);
      LOGS.set(this, from === undefined ? [] : isPath(from) ? (LOGS.get(from) ? [...LOGS.get(from)] : null) : parsePath(String(from)));
    }
    addPath(p, m) {
      const log = LOGS.get(this), of = LOGS.get(p);
      if (log && of) log.push(['addPath', [[...of], m ? [m.a ?? m.m11 ?? 1, m.b ?? m.m12 ?? 0, m.c ?? m.m21 ?? 0, m.d ?? m.m22 ?? 1, m.e ?? m.m41 ?? 0, m.f ?? m.m42 ?? 0] : null]]);
      else LOGS.set(this, null);
      return super.addPath(p, ...(m ? [m] : []));
    }
    static get watched() { return true; }
    static [Symbol.hasInstance](p) { return p instanceof Native; }
  }
  for (const name of PATH_CALLS) {
    if (typeof Native.prototype[name] !== 'function') continue;
    Object.defineProperty(Path2D.prototype, name, {
      configurable: true, writable: true,
      value(...a) { const log = LOGS.get(this); if (log) log.push([name, a]); return Native.prototype[name].apply(this, a); },
    });
  }
  scope.Path2D = Path2D;
}
watchPaths();

// ---------- fonts ----------
/** Names that always give a font. */
const GENERIC = /^(serif|sans-serif|monospace|cursive|fantasy|system-ui|math|emoji|fangsong|ui-(serif|sans-serif|monospace|rounded))$/i;
const PLAIN = ['monospace', 'serif', 'sans-serif'];
const TRY = ['mmmmmmmmmmlli', 'The quick brown fox 0123456789', 'WAVE @ & % (Qg)'];
/**
 * Is a font there? A text set in it and, where it is missing, in a plain font is as wide as in the plain font alone when it
 * is not there. So when that is true for each of three plain fonts that differ from each other, it is not: false. When one of
 * them gives another width, it is: true. When the plain fonts are all alike, nothing can be told: undefined.
 */
export function provenFont(family, width, texts = TRY) {
  if (GENERIC.test(family)) return true;
  const q = '"' + family.replace(/["\\]/g, '\\$&') + '", ';
  let told = false;
  for (const s of texts) {
    const alone = PLAIN.map((f) => width('72px ' + f, s));
    if (!alone.every(Number.isFinite)) return undefined;
    if (PLAIN.some((f, i) => width('72px ' + q + f, s) !== alone[i])) return true;
    told = told || alone.some((w) => w !== alone[0]);
  }
  return told ? false : undefined;
}

const WIDE_BLENDS = new Set(['copy', 'source-in', 'source-out', 'destination-in', 'destination-atop']);
/** Calls of a context that paint nothing. */
const SILENT = new Set(['measureText', 'getImageData', 'createImageData', 'createPattern', 'isPointInPath', 'isPointInStroke', 'getContextAttributes', 'isContextLost']);

/** How a rectangle [x0,y0,x1,y1] lies to a filled outline: 'in', 'out' or 'cut'. */
function placeIn(box, clip) {
  const [x0, y0, x1, y1] = box, mx = (x0 + x1) / 2, my = (y0 + y1) / 2;
  let turns = 0, crossings = 0;
  for (const ring of clip.rings) {
    for (let i = 0; i < ring.length; i++) {
      const [ax, ay] = ring[i], [bx, by] = ring[(i + 1) % ring.length];
      // the part of the edge that lies in the open rectangle
      let from = 0, to = 1;
      for (const [p, d, lo, hi] of [[ax, bx - ax, x0, x1], [ay, by - ay, y0, y1]]) {
        if (d === 0) { if (p <= lo || p >= hi) to = -1; } else { const u = (lo - p) / d, v = (hi - p) / d; from = Math.max(from, Math.min(u, v)); to = Math.min(to, Math.max(u, v)); }
      }
      if (to > from) return 'cut';
      if ((ay <= my) !== (by <= my) && ax + ((my - ay) / (by - ay)) * (bx - ax) > mx) { turns += by > ay ? 1 : -1; crossings++; }
    }
  }
  return (clip.evenodd ? crossings % 2 : turns) ? 'in' : 'out';
}

export class Canvas2DRecorder {
  /**
   * @param {object} o size [w,h], fps, duration; ctx (a real 2D context, optional); fontLoaded(family) -> true, false, or undefined
   *   when it cannot tell (optional; by default the font is measured, see provenFont); header: extra header fields (safe, background, ...).
   */
  constructor(o) {
    if (!o || !Array.isArray(o.size)) throw new Error('Canvas2DRecorder needs size: [width, height]');
    this.size = o.size; this.fps = o.fps; this.duration = o.duration;
    this.real = o.ctx || null;
    this.extraHeader = o.header || {};
    this.fontLoaded = o.fontLoaded || ((f, texts) => this._provenFont(f, texts));
    this.families = new Map(); // family -> { first: what was known when it was first used, texts: some of what is set in it }
    this.notes = new Map(); // text -> count
    this.bad = new Map(); // the calls and properties that were given a number that is not finite -> where first
    this.samples = [];
    this.ops = null;
    this.t = null;
    this.tagId = undefined;
    this.s = DEFAULTS();
    this.stack = [];
    this.path = [];
    this.pathExact = true;
    this.ctx = this._makeProxy();
  }

  note(text) { this.notes.set(text, (this.notes.get(text) || 0) + 1); }
  /** A call or a property that was given a number that is not finite. A browser draws nothing for the call and keeps the old value, without a word. */
  _numbers(name, values) {
    const wrong = values.find((v) => (typeof v === 'number' ? !Number.isFinite(v) : typeof v === 'string' && /\bNaN\b|\bInfinity\b/.test(v)));
    if (wrong === undefined || this.bad.has(name)) return;
    const at = this.t === null ? '' : ' at ' + Math.round(this.t * 1e3) / 1e3 + ' s', on = this.tagId === undefined ? '' : ', drawing ' + this.tagId;
    this.bad.set(name, name + ' was given ' + (typeof wrong === 'string' ? '"' + wrong + '"' : wrong) + ' (first' + at + on + ')');
    this.note(this.bad.get(name) + ': a browser leaves it out');
  }

  /** Name what is drawn next. tag('id') holds until tag(null); tag('id', fn) holds while fn runs. */
  tag(id, fn) {
    if (typeof fn === 'function') {
      const before = this.tagId; this.tagId = id;
      try { return fn(); } finally { this.tagId = before; }
    }
    this.tagId = id === null ? undefined : id;
    return this;
  }

  beginFrame(t) {
    if (this.ops) throw new Error('beginFrame twice without endFrame');
    this.t = t; this.ops = []; this.s = DEFAULTS(); this.stack = []; this.path = []; this.pathExact = true; this.tagId = undefined;
    if (this.real) { if (this.real.reset) this.real.reset(); else if (this.real.resetTransform) this.real.resetTransform(); }
  }
  endFrame() {
    if (!this.ops) throw new Error('endFrame without beginFrame');
    this.samples.push({ t: this.t, ops: this.ops });
    this.ops = null;
  }
  /** Calls draw(ctx, t, k) for every frame k at t = k / fps. draw must draw the frame at t from t alone. */
  async record(draw) {
    const n = frameCount(this.fps, this.duration);
    for (let k = 0; k < n; k++) {
      const t = k / this.fps;
      this.beginFrame(t);
      await draw(this.ctx, t, k);
      this.endFrame();
    }
    return this;
  }

  film() {
    const h = { size: this.size, fps: this.fps, duration: this.duration, sampling: 'frames', recorder: NAME + ' canvas2d', ...this.extraHeader };
    if (!h.fonts && this.families.size) {
      h.fonts = [...this.families].sort((a, b) => (a[0] < b[0] ? -1 : 1)).map(([family, f]) => {
        // texts drawn before a font was there are drawn in another one, also when it came later
        const loaded = f.first === undefined ? this.fontLoaded(family, [...TRY, ...f.texts]) : f.first;
        return typeof loaded === 'boolean' ? { family, loaded } : { family };
      });
    }
    if (this.notes.size) h.ext = { ...(h.ext || {}), recorder_notes: [...this.notes].map(([t, n]) => t + ' (' + n + ' times)') };
    const f = new Film(h);
    for (const s of this.samples) f.sample(s.t, { ops: s.ops });
    const text = f.toJSONL.bind(f), bad = [...this.bad.values()].slice(0, 5).join('; ');
    f.toJSONL = () => {
      // say which call it was: the film only knows that a number is wrong
      try { return text(); } catch (e) { throw bad && /not finite/.test(e.message) ? new Error(e.message + '. ' + bad) : e; }
    };
    return f;
  }

  // ---------- internals ----------
  _provenFont(family, texts) {
    let c = this.ruler;
    if (c === undefined) {
      if (globalThis.document && globalThis.document.createElement) c = globalThis.document.createElement('canvas').getContext('2d');
      else if (globalThis.OffscreenCanvas) c = new globalThis.OffscreenCanvas(8, 8).getContext('2d');
      this.ruler = c = c || null;
    }
    const own = c || (this.real && this.real.measureText ? this.real : null);
    if (!own) return GENERIC.test(family) ? true : undefined;
    const before = own.font;
    const width = (font, s) => { own.font = font; const m = own.measureText(s); return m ? m.width : NaN; };
    try { return provenFont(family, width, texts); } finally { if (before !== undefined) own.font = before; }
  }

  /** Something was drawn, and nobody knows what: it may be anywhere in the clip. */
  _unknown(kind, why) {
    this.note(why);
    const c = this.s.clip;
    this._push({ kind, box: toBox(c ? c.box : [0, 0, this.size[0], this.size[1]]), inexact: true });
  }
  /** Runs fn with the calls of a Path2D as the current path. */
  _withPath(p, fn) {
    const log = LOGS.get(p), kept = [this.path, this.pathExact, this.cur];
    if (!log) return false;
    [this.path, this.pathExact, this.cur] = [[], true, null];
    try { this._play(log); fn(); } finally { [this.path, this.pathExact, this.cur] = kept; }
    return true;
  }
  _play(log) {
    for (const [name, a] of log) {
      if (name !== 'addPath') { this._add[name](...a); continue; }
      const m = this.s.m;
      if (a[1]) this.s.m = matMul(m, a[1]);
      try { this._play(a[0]); } finally { this.s.m = m; }
    }
  }
  /** Puts pixels down as they are: no transform, clip, alpha or blend counts. */
  _pixels(im, dx, dy, sx = 0, sy = 0, sw = im.width, sh = im.height) {
    if (sw < 0) { sx += sw; sw = -sw; }
    if (sh < 0) { sy += sh; sh = -sh; }
    const x0 = Math.max(0, sx, -dx), y0 = Math.max(0, sy, -dy);
    const x1 = Math.min(im.width, sx + sw, this.size[0] - dx), y1 = Math.min(im.height, sy + sh, this.size[1] - dy);
    if (!(x1 > x0 && y1 > y0)) return;
    const op = { kind: 'image', box: [dx + x0, dy + y0, x1 - x0, y1 - y0] };
    const d = im.data, whole = [x0, y0, x1, y1].every(Number.isInteger);
    if (d && d.length === 4 * im.width * im.height && whole && !(typeof Float32Array !== 'undefined' && d instanceof Float32Array)) {
      const lo = [255, 255, 255, 255], hi = [0, 0, 0, 0];
      for (let y = y0; y < y1; y++) {
        for (let i = 4 * (y * im.width + x0), e = i + 4 * (x1 - x0); i < e; i += 4) {
          for (let k = 0; k < 4; k++) { const v = d[i + k]; if (v < lo[k]) lo[k] = v; if (v > hi[k]) hi[k] = v; }
        }
      }
      const same = lo.every((v, k) => v === hi[k]);
      if (lo[3] === 255) { op.paint = same ? [lo[0], lo[1], lo[2], 1] : { range: [[...lo.slice(0, 3), 1], [...hi.slice(0, 3), 1]] }; if (same) op.kind = 'fill'; }
      else op.inexact = true; // it also takes away what was there
    } else op.inexact = true;
    const s = this.s;
    this.s = { ...DEFAULTS(), m: s.m };
    try { this._push(op); } finally { this.s = s; }
  }
  _unwrap(v) { return v && v.__flGradient ? v.real : v; }

  _paint(style) {
    if (style && style.__flGradient) {
      const g = style, stops = g.stops.map(([o, c]) => [o, parseColor(c)]);
      if (!stops.length || stops.some(([, c]) => !c)) return undefined;
      if (g.kind === 'linear') {
        const [x0, y0] = apply(this.s.m, g.pts[0], g.pts[1]), [x1, y1] = apply(this.s.m, g.pts[2], g.pts[3]);
        return { linear: [x0, y0, x1, y1], stops: [...stops].sort((a, b) => a[0] - b[0]) };
      }
      const lo = [0, 0, 0, 1], hi = [0, 0, 0, 0];
      for (let i = 0; i < 4; i++) { lo[i] = Math.min(...stops.map(([, c]) => c[i])); hi[i] = Math.max(...stops.map(([, c]) => c[i])); }
      lo[3] = 0; // a radial or conic gradient may leave some pixels unpainted
      return { range: [lo, hi] };
    }
    if (typeof style === 'string') { const c = parseColor(style); return c || undefined; }
    return undefined; // a pattern, or a colour this recorder cannot read: unknown
  }

  _push(op) {
    const s = this.s;
    if (!this.ops) throw new Error('draw call outside a frame: use record() or beginFrame(t)');
    if (this.tagId !== undefined) op.id = this.tagId;
    if (s.alpha !== 1) op.alpha = s.alpha;
    if (s.composite !== 'source-over') op.blend = s.composite;
    let inexact = op.inexact === true;
    if (s.filter && s.filter !== 'none') inexact = true;
    const shadow = (s.shadowBlur > 0 || s.shadowOffsetX !== 0 || s.shadowOffsetY !== 0) && (parseColor(s.shadowColor) || [0, 0, 0, 1])[3] > 0;
    if (shadow && op.kind !== 'text') inexact = true;
    if (shadow && op.kind === 'text') op.text.halo = true;
    if (s.dash.length && (op.kind === 'stroke' || op.width !== undefined)) inexact = true;
    if (s.clip) {
      const c = s.clip;
      op.clip = toBox(c.box);
      if (!c.exact) inexact = true;
      if (!inexact || c.exact) {
        // of the clips by a path, those that cut the part of it that is in the clip box
        const [bx, by, bw, bh] = op.box, b = [Math.max(bx, c.box[0]), Math.max(by, c.box[1]), Math.min(bx + bw, c.box[2]), Math.min(by + bh, c.box[3])];
        if (b[2] <= b[0] || b[3] <= b[1]) { if (inexact || shadow || WIDE_BLENDS.has(s.composite)) b[2] = b[0] - 1; else return; } // nothing of it is in the clip
        const at = c.paths.map((p) => (b[2] < b[0] ? 'cut' : placeIn(b, p)));
        if (at.includes('out') && !shadow && !(s.filter && s.filter !== 'none') && !WIDE_BLENDS.has(s.composite)) return;
        const cut = c.paths.filter((_, i) => at[i] !== 'in');
        const plain = (op.kind === 'fill' || op.kind === 'image') && !op.rings;
        const holds = bx <= c.box[0] && by <= c.box[1] && bx + bw >= c.box[2] && by + bh >= c.box[3];
        if (cut.length === 1 && plain && holds) {
          // a rectangle that fills the clip has the shape of the clip
          op.rings = cut[0].rings.map((r) => r.slice());
          if (cut[0].evenodd) op.evenodd = true;
          op.box = toBox(bboxOf(cut[0].rings.flat()));
        } else if (cut.length) inexact = true;
      }
    }
    if (WIDE_BLENDS.has(s.composite)) {
      // these take away what is outside of the thing that is drawn
      op.box = op.clip || [0, 0, this.size[0], this.size[1]];
      delete op.rings; delete op.evenodd; delete op.paint; delete op.width;
      inexact = true;
    }
    if (inexact) op.inexact = true; else delete op.inexact;
    // keys in a steady order
    const order = ['id', 'kind', 'box', 'rings', 'evenodd', 'width', 'paint', 'alpha', 'blend', 'clip', 'inexact', 'text'];
    const out = {};
    for (const k of order) if (op[k] !== undefined) out[k] = op[k];
    this.ops.push(out);
  }

  _rectOp(kind, x, y, w, h) {
    const m = this.s.m;
    const c = [apply(m, x, y), apply(m, x + w, y), apply(m, x + w, y + h), apply(m, x, y + h)];
    const op = { kind, box: toBox(bboxOf(c)) };
    if (kind === 'stroke') {
      const lw = this.s.lineWidth * scaleOf(m), e = this._strokeGrow(c, true, this.s.lineWidth * maxScale(m));
      op.box = toBox(grow(bboxOf(c), e)); op.rings = [[...c, c[0]]]; op.width = lw;
      if (maxScale(m) > scaleOf(m) * (1 + 1e-6)) op.inexact = true; // stretched unevenly: the line is thicker one way
    } else if (!axisAligned(m)) op.rings = [c];
    return op;
  }

  _strokeGrow(pts, closed, lw) {
    const s = this.s, hw = lw / 2;
    if (s.lineJoin === 'round' && s.lineCap === 'round') return hw;
    let g = hw;
    if (s.lineCap === 'square') g = Math.max(g, hw * Math.SQRT2);
    if (s.lineJoin === 'miter') {
      const n = pts.length;
      for (let i = 0; i < n; i++) {
        if (!closed && (i === 0 || i === n - 1)) continue;
        const a = pts[(i + n - 1) % n], b = pts[i], c = pts[(i + 1) % n];
        const u = [a[0] - b[0], a[1] - b[1]], v = [c[0] - b[0], c[1] - b[1]];
        const lu = Math.hypot(...u), lv = Math.hypot(...v);
        if (lu < 1e-12 || lv < 1e-12) continue;
        const cos = (u[0] * v[0] + u[1] * v[1]) / (lu * lv), sinHalf = Math.sqrt(Math.max(0, (1 - cos) / 2));
        const ratio = sinHalf < 1e-9 ? Infinity : 1 / sinHalf;
        g = Math.max(g, hw * (ratio > s.miterLimit ? 1 : ratio));
      }
    }
    return g;
  }

  _pathOp(kind, rule) {
    if (!this.path.length) return;
    const all = this.path.flatMap((p) => p.pts);
    if (!all.length) return;
    const bb = bboxOf(all);
    const op = { kind, box: toBox(bb) };
    if (!this.pathExact) op.inexact = true;
    if (kind === 'fill') {
      if (rule === 'evenodd') op.evenodd = true;
      const single = this.path.length === 1 ? this.path[0].pts : null;
      const p = single && single.length === 5 && single[0][0] === single[4][0] && single[0][1] === single[4][1] ? single.slice(0, 4) : single;
      const rect = p && p.length === 4 && (axisAligned(this.s.m)) && isRect(p);
      if (!rect) op.rings = this.path.map((q) => q.pts.slice());
    } else {
      const lw = this.s.lineWidth * scaleOf(this.s.m);
      op.width = lw;
      if (maxScale(this.s.m) > scaleOf(this.s.m) * (1 + 1e-6)) op.inexact = true; // stretched unevenly: the line is thicker one way
      op.rings = this.path.map((q) => (q.closed && q.pts.length ? [...q.pts, q.pts[0]] : q.pts.slice()));
      const g = Math.max(...this.path.map((q) => this._strokeGrow(q.pts, q.closed, this.s.lineWidth * maxScale(this.s.m))));
      op.box = toBox(grow(bb, g));
    }
    op.paint = this._paint(kind === 'fill' ? this.s.fill : this.s.stroke);
    this._push(op);
  }

  _text(kind, str, x, y, most) {
    if (most !== undefined && !(most > 0)) return; // no room: a context paints nothing
    const s = this.s, f = parseFont(s.font), sc = scaleOf(s.m);
    if (!f) { this.note('text with a font this recorder could not read: skipped'); return; }
    let left, right, asc, desc, inexact = false;
    const met = this.real && this.real.measureText ? this.real.measureText(str) : null;
    if (met && typeof met.actualBoundingBoxLeft === 'number' && typeof met.actualBoundingBoxAscent === 'number') {
      left = met.actualBoundingBoxLeft; right = met.actualBoundingBoxRight; asc = met.actualBoundingBoxAscent; desc = met.actualBoundingBoxDescent;
    } else {
      const w = 0.55 * f.px * [...String(str)].length;
      const al = s.textAlign === 'center' ? 0.5 : s.textAlign === 'right' || s.textAlign === 'end' ? 1 : 0;
      left = w * al; right = w * (1 - al);
      const top = { top: 0.0, hanging: 0.2, middle: 0.5, alphabetic: 0.8, ideographic: 0.9, bottom: 1.0 }[s.textBaseline] ?? 0.8;
      asc = f.px * top; desc = f.px * (1 - top); // the em box around the baseline
      inexact = true;
      this.note('text size estimated, no measureText');
    }
    // text wider than the room it is given is squeezed toward its anchor
    const wide = met && typeof met.width === 'number' ? met.width : left + right;
    if (wide > most) { left *= most / wide; right *= most / wide; }
    const known = this.families.get(f.family) || { first: this.fontLoaded(f.family, [...TRY, String(str)]), texts: new Set() };
    this.families.set(f.family, known);
    if (known.texts.size < 20) known.texts.add(String(str));
    const c = [apply(s.m, x - left, y - asc), apply(s.m, x + right, y - asc), apply(s.m, x + right, y + desc), apply(s.m, x - left, y + desc)];
    const op = { kind: 'text', box: toBox(bboxOf(c)) };
    if (!axisAligned(s.m)) op.rings = [c];
    if (kind === 'stroke') {
      // letters drawn as lines: half of the line lies outside of them
      op.width = s.lineWidth * sc;
      op.box = toBox(grow(bboxOf(c), (s.lineWidth * maxScale(s.m)) / 2));
      if (maxScale(s.m) > sc * (1 + 1e-6)) inexact = true; // stretched unevenly
    }
    if (inexact) op.inexact = true;
    op.paint = this._paint(kind === 'stroke' ? s.stroke : s.fill);
    op.text = { string: String(str), px: f.px * sc, family: f.family };
    if (f.weight !== 400) op.text.weight = f.weight;
    this._push(op);
  }

  _arcPoints(cx, cy, rx, ry, rot, a0, a1, ccw) {
    let d = a1 - a0;
    const TAU = Math.PI * 2;
    if (!ccw) { if (d >= TAU) d = TAU; else while (d < 0) d += TAU; } else { if (d <= -TAU) d = -TAU; else while (d > 0) d -= TAU; }
    const rdev = Math.max(rx, ry) * scaleOf(this.s.m);
    const step = rdev <= TOL ? Math.PI / 2 : Math.max(2 * Math.acos(Math.max(-1, 1 - TOL / rdev)), 0.005);
    const n = Math.max(1, Math.ceil(Math.abs(d) / Math.min(step, Math.PI / 2)));
    const pts = [];
    const cr = Math.cos(rot), sr = Math.sin(rot);
    for (let i = 0; i <= n; i++) {
      const a = a0 + (d * i) / n, ex = rx * Math.cos(a), ey = ry * Math.sin(a);
      pts.push([cx + ex * cr - ey * sr, cy + ex * sr + ey * cr]);
    }
    return pts;
  }

  _lineTo(x, y) { // user space; the point is transformed now
    const p = apply(this.s.m, x, y);
    const sub = this.path[this.path.length - 1];
    if (!sub || sub.closed) { this.path.push({ pts: [p], closed: false }); this.cur = p; return; }
    sub.pts.push(p); this.cur = p;
  }
  _moveTo(x, y) { const p = apply(this.s.m, x, y); this.path.push({ pts: [p], closed: false }); this.cur = p; }
  _userCur() {
    // current point in user space (inverse of the transform), for curves that start at it
    const m = this.s.m, det = m[0] * m[3] - m[1] * m[2];
    if (!this.cur || Math.abs(det) < 1e-12) return null;
    const x = this.cur[0] - m[4], y = this.cur[1] - m[5];
    return [(m[3] * x - m[2] * y) / det, (-m[1] * x + m[0] * y) / det];
  }

  _makeProxy() {
    const R = this, rec = this;
    const fwd = (name, args) => { if (R.real && typeof R.real[name] === 'function') return R.real[name](...Array.from(args, (a) => R._unwrap(a))); };
    const matrixArg = (a) => (a.length === 1 && a[0] && typeof a[0].a === 'number' ? [a[0].a, a[0].b, a[0].c, a[0].d, a[0].e, a[0].f] : a);
    const add = (R._add = {
      closePath() { const sub = R.path[R.path.length - 1]; if (sub && sub.pts.length) { sub.closed = true; R.cur = sub.pts[0]; } },
      moveTo(x, y) { R._moveTo(x, y); },
      lineTo(x, y) { R._lineTo(x, y); },
      rect(x, y, w, h) {
        const m = R.s.m, c = [apply(m, x, y), apply(m, x + w, y), apply(m, x + w, y + h), apply(m, x, y + h)];
        R.path.push({ pts: [...c, c[0]], closed: true }); R.cur = c[0];
      },
      roundRect(x, y, w, h, r = 0) {
        const rr = (Array.isArray(r) ? r : [r]).map((v) => (typeof v === 'number' ? v : v && v.x) || 0);
        const [tl, tr, br, bl] = rr.length === 1 ? [rr[0], rr[0], rr[0], rr[0]] : rr.length === 2 ? [rr[0], rr[1], rr[0], rr[1]] : rr.length === 3 ? [rr[0], rr[1], rr[2], rr[1]] : rr;
        const k = Math.min(1, Math.abs(w) / Math.max(tl + tr, 1e-9), Math.abs(w) / Math.max(bl + br, 1e-9), Math.abs(h) / Math.max(tl + bl, 1e-9), Math.abs(h) / Math.max(tr + br, 1e-9));
        const [a, b, c, d] = [tl, tr, br, bl].map((v) => v * k);
        const P = Math.PI;
        const pts = [
          ...R._arcPoints(x + a, y + a, a, a, 0, P, 1.5 * P, false), ...R._arcPoints(x + w - b, y + b, b, b, 0, 1.5 * P, 2 * P, false),
          ...R._arcPoints(x + w - c, y + h - c, c, c, 0, 0, 0.5 * P, false), ...R._arcPoints(x + d, y + h - d, d, d, 0, 0.5 * P, P, false),
        ].map(([px, py]) => apply(R.s.m, px, py));
        R.path.push({ pts: [...pts, pts[0]], closed: true }); R.cur = pts[0];
      },
      arc(x, y, r, a0, a1, ccw = false) {
        const pts = R._arcPoints(x, y, r, r, 0, a0, a1, ccw).map(([px, py]) => apply(R.s.m, px, py));
        const sub = R.path[R.path.length - 1];
        if (!sub || sub.closed) R.path.push({ pts, closed: false }); else sub.pts.push(...pts);
        R.cur = pts[pts.length - 1];
      },
      ellipse(x, y, rx, ry, rot, a0, a1, ccw = false) {
        const pts = R._arcPoints(x, y, rx, ry, rot, a0, a1, ccw).map(([px, py]) => apply(R.s.m, px, py));
        const sub = R.path[R.path.length - 1];
        if (!sub || sub.closed) R.path.push({ pts, closed: false }); else sub.pts.push(...pts);
        R.cur = pts[pts.length - 1];
      },
      arcTo(x1, y1, x2, y2, r) {
        // the circle of radius r that touches both lines; HTML Standard, "building paths"
        const p0 = R._userCur();
        if (!R.cur) { R._moveTo(x1, y1); return; }
        if (!p0) { R.pathExact = false; R._lineTo(x1, y1); return; } // a transform without an inverse
        const u = [p0[0] - x1, p0[1] - y1], v = [x2 - x1, y2 - y1], lu = Math.hypot(...u), lv = Math.hypot(...v);
        const cross = u[0] * v[1] - u[1] * v[0];
        if (!r || !lu || !lv || Math.abs(cross) <= 1e-12 * lu * lv) { R._lineTo(x1, y1); return; }
        const half = Math.acos(Math.max(-1, Math.min(1, (u[0] * v[0] + u[1] * v[1]) / (lu * lv)))) / 2, far = r / Math.tan(half);
        const a = [x1 + (u[0] / lu) * far, y1 + (u[1] / lu) * far], b = [x1 + (v[0] / lv) * far, y1 + (v[1] / lv) * far];
        const mid = [u[0] / lu + v[0] / lv, u[1] / lu + v[1] / lv], lm = Math.hypot(...mid), k = r / Math.sin(half);
        const c = [x1 + (mid[0] / lm) * k, y1 + (mid[1] / lm) * k];
        add.arc(c[0], c[1], r, Math.atan2(a[1] - c[1], a[0] - c[0]), Math.atan2(b[1] - c[1], b[0] - c[0]), cross > 0);
      },
      quadraticCurveTo(cx, cy, x, y) {
        const p0 = R.cur, c = apply(R.s.m, cx, cy), p = apply(R.s.m, x, y);
        if (p0) {
          const dd = Math.hypot(p0[0] - 2 * c[0] + p[0], p0[1] - 2 * c[1] + p[1]), n = Math.max(1, Math.ceil(Math.sqrt(dd / (4 * TOL))));
          for (let i = 1; i < n; i++) { const t = i / n, u = 1 - t; R._pushDev([u * u * p0[0] + 2 * u * t * c[0] + t * t * p[0], u * u * p0[1] + 2 * u * t * c[1] + t * t * p[1]]); }
        }
        R._pushDev(p);
      },
      bezierCurveTo(x1, y1, x2, y2, x, y) {
        const p0 = R.cur, a = apply(R.s.m, x1, y1), b = apply(R.s.m, x2, y2), p = apply(R.s.m, x, y);
        if (p0) {
          const dd = Math.max(Math.hypot(p0[0] - 2 * a[0] + b[0], p0[1] - 2 * a[1] + b[1]), Math.hypot(a[0] - 2 * b[0] + p[0], a[1] - 2 * b[1] + p[1]));
          const n = Math.max(1, Math.ceil(Math.sqrt((0.75 * dd) / TOL)));
          for (let i = 1; i < n; i++) {
            const t = i / n, u = 1 - t, k0 = u * u * u, k1 = 3 * u * u * t, k2 = 3 * u * t * t, k3 = t * t * t;
            R._pushDev([k0 * p0[0] + k1 * a[0] + k2 * b[0] + k3 * p[0], k0 * p0[1] + k1 * a[1] + k2 * b[1] + k3 * p[1]]);
          }
        }
        R._pushDev(p);
      },
    });
    const methods = {
      save() { R.stack.push({ s: { ...R.s, m: [...R.s.m], dash: [...R.s.dash] } }); return fwd('save', arguments); },
      restore() { const p = R.stack.pop(); if (p) R.s = p.s; return fwd('restore', arguments); },
      reset() { R.s = DEFAULTS(); R.stack = []; R.path = []; return fwd('reset', arguments); },
      setTransform(...a) { a = matrixArg(a); R.s.m = a.length === 6 ? [...a] : [1, 0, 0, 1, 0, 0]; return fwd('setTransform', arguments); },
      resetTransform() { R.s.m = [1, 0, 0, 1, 0, 0]; return fwd('resetTransform', arguments); },
      transform(...a) { R.s.m = matMul(R.s.m, a); return fwd('transform', arguments); },
      translate(x, y) { R.s.m = matMul(R.s.m, [1, 0, 0, 1, x, y]); return fwd('translate', arguments); },
      scale(x, y) { R.s.m = matMul(R.s.m, [x, 0, 0, y, 0, 0]); return fwd('scale', arguments); },
      rotate(a) { const c = Math.cos(a), s = Math.sin(a); R.s.m = matMul(R.s.m, [c, s, -s, c, 0, 0]); return fwd('rotate', arguments); },
      getTransform() { const m = R.s.m; return R.real && R.real.getTransform ? R.real.getTransform() : { a: m[0], b: m[1], c: m[2], d: m[3], e: m[4], f: m[5] }; },
      setLineDash(d) { R.s.dash = (d || []).filter((x) => x > 0); return fwd('setLineDash', arguments); },
      getLineDash() { return R.real && R.real.getLineDash ? R.real.getLineDash() : [...R.s.dash]; },
      putImageData(im, x, y, ...d) { R._pixels(im, x, y, ...d); return fwd('putImageData', arguments); },
      createLinearGradient(...p) { return R._gradient('linear', p, fwd('createLinearGradient', p)); },
      createRadialGradient(...p) { return R._gradient('radial', p, fwd('createRadialGradient', p)); },
      createConicGradient(...p) { return R._gradient('conic', p, fwd('createConicGradient', p)); },
      beginPath() { R.path = []; R.pathExact = true; R.cur = null; return fwd('beginPath', arguments); },
      fill(a, b) {
        if (!isPath(a)) R._pathOp('fill', a);
        else if (!R._withPath(a, () => R._pathOp('fill', b))) R._unknown('fill', UNSEEN);
        return fwd('fill', arguments);
      },
      stroke(a) {
        if (!isPath(a)) R._pathOp('stroke');
        else if (!R._withPath(a, () => R._pathOp('stroke'))) R._unknown('stroke', UNSEEN);
        return fwd('stroke', arguments);
      },
      clip(a, b) {
        if (!isPath(a)) R._clipPath(a);
        else if (!R._withPath(a, () => R._clipPath(b))) { R.note(UNSEEN); R._clipBox(null, false); }
        return fwd('clip', arguments);
      },
      fillRect(x, y, w, h) { const op = R._rectOp('fill', x, y, w, h); op.paint = R._paint(R.s.fill); R._push(op); return fwd('fillRect', arguments); },
      strokeRect(x, y, w, h) { const op = R._rectOp('stroke', x, y, w, h); op.paint = R._paint(R.s.stroke); R._push(op); return fwd('strokeRect', arguments); },
      clearRect(x, y, w, h) { R._clear(x, y, w, h); return fwd('clearRect', arguments); },
      fillText(t, x, y, w) { R._text('fill', t, x, y, w); return fwd('fillText', arguments); },
      strokeText(t, x, y, w) { R._text('stroke', t, x, y, w); return fwd('strokeText', arguments); },
      drawImage(img, ...a) {
        const iw = img && (img.width || img.naturalWidth || img.videoWidth || 0), ih = img && (img.height || img.naturalHeight || img.videoHeight || 0);
        let x, y, w, h;
        if (a.length >= 8) [, , , , x, y, w, h] = a; else if (a.length >= 4) [x, y, w, h] = a; else { [x, y] = a; w = iw; h = ih; }
        if (w === undefined || h === undefined || (!w && !h)) R._unknown('image', 'image of unknown size: it may be anywhere');
        else { const op = R._rectOp('fill', x, y, w, h); op.kind = 'image'; R._push(op); } return fwd('drawImage', [img, ...a]);
      },
    };
    for (const name of PATH_CALLS) methods[name] = (...a) => { add[name](...a); return fwd(name, a); };
    const handler = {
      get(_, prop) {
        if (NUMBERS.has(prop)) return (...a) => { R._numbers(prop + '()', a.slice(prop === 'fillText' || prop === 'strokeText' ? 1 : 0)); return methods[prop](...a); };
        if (prop in methods) return methods[prop];
        if (prop in STATE_OF) return R.s[STATE_OF[prop]];
        if (prop === 'recorder') return rec;
        if (R.real) {
          const v = R.real[prop];
          if (typeof v !== 'function') return v;
          if (SILENT.has(prop)) return v.bind(R.real);
          return (...a) => { R._unknown('image', String(prop) + '() is not known to this recorder: it may have drawn anywhere'); return v.apply(R.real, a); };
        }
        if (prop === 'canvas') return { width: R.size[0], height: R.size[1] };
        if (prop === 'measureText') return undefined;
        return undefined;
      },
      set(_, prop, v) {
        if (typeof v === 'number' || typeof v === 'string') R._numbers(String(prop), [v]);
        if (prop in STATE_OF) {
          R.s[STATE_OF[prop]] = v;
          if (R.real) R.real[prop] = R._unwrap(v);
          return true;
        }
        if (R.real) R.real[prop] = v;
        else R.ext = Object.assign(R.ext || {}, { [prop]: v });
        return true;
      },
      has(_, prop) { return prop in methods || prop in STATE_OF || (R.real ? prop in R.real : false); },
    };
    return new Proxy({}, handler);
  }

  _pushDev(p) { const sub = this.path[this.path.length - 1]; if (!sub || sub.closed) this.path.push({ pts: [p], closed: false }); else sub.pts.push(p); this.cur = p; }

  _gradient(kind, pts, real) {
    const g = { __flGradient: true, kind, pts, stops: [], real };
    g.addColorStop = (o, c) => { g.stops.push([o, c]); if (real && real.addColorStop) real.addColorStop(o, c); };
    return g;
  }

  _clipPath(rule) {
    const all = this.path.flatMap((p) => p.pts);
    if (!all.length) { this._clipBox([0, 0, 0, 0], true); return; }
    const p = this.path.length === 1 ? this.path[0].pts : null;
    const q = p && p.length === 5 && p[0][0] === p[4][0] && p[0][1] === p[4][1] ? p.slice(0, 4) : p;
    const rect = !!q && q.length === 4 && axisAligned(this.s.m) && isRect(q);
    this._clipBox(bboxOf(all), true, rect ? null : { rings: this.path.map((s) => s.pts.slice()), evenodd: rule === 'evenodd' });
  }
  /** exact: the clip is this box and the outlines in paths, all of them. */
  _clipBox(box, exact, path = null) {
    const cur = this.s.clip, paths = [...(cur ? cur.paths : []), ...(path ? [path] : [])];
    if (!box) { this.s.clip = { box: cur ? cur.box : [0, 0, this.size[0], this.size[1]], exact: false, paths }; return; }
    const b = cur ? [Math.max(cur.box[0], box[0]), Math.max(cur.box[1], box[1]), Math.min(cur.box[2], box[2]), Math.min(cur.box[3], box[3])] : box;
    if (b[2] < b[0]) b[2] = b[0];
    if (b[3] < b[1]) b[3] = b[1];
    this.s.clip = { box: b, exact: exact && (!cur || cur.exact), paths };
  }

  _clear(x, y, w, h) {
    const m = this.s.m, c = [apply(m, x, y), apply(m, x + w, y + h)], bb = bboxOf(c);
    const full = axisAligned(m) && bb[0] <= 0 && bb[1] <= 0 && bb[2] >= this.size[0] && bb[3] >= this.size[1] && !this.s.clip;
    if (full) { this.ops.length = 0; return; }
    // a partial clear erases part of what was drawn: say so on every operation it touches
    for (const op of this.ops) {
      const [ox, oy, ow, oh] = op.box;
      if (ox < bb[2] && ox + ow > bb[0] && oy < bb[3] && oy + oh > bb[1]) op.inexact = true;
    }
    this.note('clearRect over part of earlier drawing: those operations are marked inexact');
  }
}

// the calls that take numbers
const NUMBERS = new Set([
  ...['moveTo', 'lineTo', 'rect', 'roundRect', 'arc', 'arcTo', 'ellipse', 'quadraticCurveTo', 'bezierCurveTo', 'translate', 'scale', 'rotate'],
  ...['transform', 'setTransform', 'fillRect', 'strokeRect', 'clearRect', 'fillText', 'strokeText', 'drawImage'],
]);
const UNSEEN = 'a Path2D that was made before this recorder was loaded: its shape is not known';
function grow(b, e) { return [b[0] - e, b[1] - e, b[2] + e, b[3] + e]; }
function isRect(p) {
  // four points, each side along an axis
  const ok = (a, b) => Math.abs(a[0] - b[0]) < 1e-6 || Math.abs(a[1] - b[1]) < 1e-6;
  return p.length === 4 && ok(p[0], p[1]) && ok(p[1], p[2]) && ok(p[2], p[3]) && ok(p[3], p[0]);
}
