// Film writer for JavaScript. No dependencies. See docs/FORMAT.md.
// Builds a film in memory, checks the numbers the way the reader will, and gives back JSON Lines.

/** The program that reads the films. */
export const NAME = 'video2proof';

/** Round to 1e-6 and drop negative zero: films stay short and the same input gives the same bytes. */
export function round(x) {
  if (typeof x === 'number') {
    if (!Number.isFinite(x)) throw new Error('film: a number is not finite (' + x + ')');
    const r = Math.round(x * 1e6) / 1e6;
    return r === 0 ? 0 : r;
  }
  if (Array.isArray(x)) return x.map(round);
  if (x && typeof x === 'object') {
    const o = {};
    // times keep nine digits: they must stay within a hundredth of a frame of k / fps over a long film
    for (const k of Object.keys(x)) if (x[k] !== undefined) o[k] = k === 't' && typeof x[k] === 'number' && Number.isFinite(x[k]) ? Math.round(x[k] * 1e9) / 1e9 + 0 : round(x[k]);
    return o;
  }
  return x;
}

/** A column-major 4x4 (glTF, three.js): a flat array of 16 numbers, a Float32Array, or three's matrix.elements. */
export function mat4(m) {
  const a = Array.from(m);
  if (a.length !== 16) throw new Error('film: a matrix needs 16 numbers, got ' + a.length);
  return a;
}

/** From rows (numpy, Blender): [[a,b,c,d],...] to the column-major flat form the film uses. */
export function mat4FromRows(rows) {
  const out = [];
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) out.push(rows[r][c]);
  return out;
}

export const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

/** Number of samples of a film with sampling "frames". */
export function frameCount(fps, duration) {
  return Math.ceil(duration * fps - 1e-9);
}

/** Time of frame k. */
export function frameTime(k, fps) {
  return k / fps;
}

export class Film {
  /**
   * @param {object} header size [w,h], fps, duration, and any other header field. sampling defaults to "frames".
   */
  constructor(header) {
    if (!header || !Array.isArray(header.size) || !(header.fps > 0) || !(header.duration > 0)) {
      throw new Error('film: the header needs size [w,h], fps above 0 and duration above 0');
    }
    this.header = { type: 'header', format: 1, sampling: 'frames', ...header };
    this.defs = [];
    this.intents = [];
    this.heard = [];
    this.samples = [];
    this.cuts = [];
  }
  /** mesh, material, node, rig, ground: things that do not change. Pass the line without "type". */
  define(type, line) {
    if (!['mesh', 'material', 'node', 'rig', 'ground'].includes(type)) throw new Error('film: define takes mesh, material, node, rig or ground, not ' + type);
    this.defs.push({ type, ...line });
    return this;
  }
  intent(line) {
    this.intents.push({ type: 'intent', ...line });
    return this;
  }
  /** What was measured in the sound (docs/FORMAT.md, section 9). A video file brings it by itself: `video2proof record clip.mp4`. */
  sound(line) {
    this.heard = [{ type: 'sound', ...line }];
    return this;
  }
  cut(t) {
    this.cuts.push(t);
    return this;
  }
  sample(t, state) {
    this.samples.push({ type: 'sample', t, ...state });
    return this;
  }
  /** All lines, in the order the reader needs: header, definitions, intent, sound, samples, end. */
  lines() {
    const h = { ...this.header };
    if (this.cuts.length) h.cuts = [...(h.cuts || []), ...this.cuts].sort((a, b) => a - b);
    return [h, ...this.defs, ...this.intents, ...this.heard, ...this.samples, { type: 'end', samples: this.samples.length }];
  }
  toJSONL() {
    return this.lines().map((l) => JSON.stringify(round(l))).join('\n') + '\n';
  }
  /** Node only. */
  async save(path) {
    const { writeFile } = await import('node:fs/promises');
    await writeFile(path, this.toJSONL());
    return path;
  }
}
