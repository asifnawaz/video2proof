// Column-major 4x4 matrices as flat arrays of 16 numbers (glTF, three.js, the film format).

export const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

/** a * b: apply b first, then a. */
export function mul(a, b) {
  const o = new Array(16);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
    o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
  }
  return o;
}

/** Inverse of a general 4x4 by Gauss-Jordan elimination with partial pivoting, or null when it is singular. */
export function invert(m) {
  const a = Array.from({ length: 4 }, (_, r) => [m[r], m[4 + r], m[8 + r], m[12 + r], r === 0 ? 1 : 0, r === 1 ? 1 : 0, r === 2 ? 1 : 0, r === 3 ? 1 : 0]);
  for (let c = 0; c < 4; c++) {
    let p = c;
    for (let r = c + 1; r < 4; r++) if (Math.abs(a[r][c]) > Math.abs(a[p][c])) p = r;
    if (Math.abs(a[p][c]) < 1e-300 || !Number.isFinite(a[p][c])) return null;
    [a[c], a[p]] = [a[p], a[c]];
    const d = a[c][c];
    for (let k = 0; k < 8; k++) a[c][k] /= d;
    for (let r = 0; r < 4; r++) {
      if (r === c) continue;
      const f = a[r][c];
      if (f !== 0) for (let k = 0; k < 8; k++) a[r][k] -= f * a[c][k];
    }
  }
  const out = new Array(16);
  for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) out[c * 4 + r] = a[r][4 + c];
  return out;
}

export function point(m, p) {
  const w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15] || 1;
  return [
    (m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]) / w,
    (m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]) / w,
    (m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]) / w,
  ];
}

/** Axis-aligned box of the eight corners of box [min, max] moved by m. */
export function transformBox(m, box) {
  const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < 8; i++) {
    const p = point(m, [i & 1 ? box[1][0] : box[0][0], i & 2 ? box[1][1] : box[0][1], i & 4 ? box[1][2] : box[0][2]]);
    for (let k = 0; k < 3; k++) { if (p[k] < lo[k]) lo[k] = p[k]; if (p[k] > hi[k]) hi[k] = p[k]; }
  }
  return [lo, hi];
}

export function unionBox(a, b) {
  if (!a) return b;
  if (!b) return a;
  return [[Math.min(a[0][0], b[0][0]), Math.min(a[0][1], b[0][1]), Math.min(a[0][2], b[0][2])], [Math.max(a[1][0], b[1][0]), Math.max(a[1][1], b[1][1]), Math.max(a[1][2], b[1][2])]];
}

/** World to camera from a camera-to-world matrix; throws when the camera is scaled or sheared. */
export function viewFromWorld(w, label = 'camera') {
  const cols = [0, 4, 8].map((i) => Math.hypot(w[i], w[i + 1], w[i + 2]));
  if (cols.some((c) => Math.abs(c - 1) > 1e-4)) {
    throw new Error(label + ' has a scale of ' + cols.map((c) => c.toFixed(4)).join(', ') + ' in its world matrix. A film view must be a pure rotation and translation: remove the scale from the camera and its parents');
  }
  const dots = [[0, 4], [0, 8], [4, 8]].map(([i, j]) => w[i] * w[j] + w[i + 1] * w[j + 1] + w[i + 2] * w[j + 2]);
  if (dots.some((d) => Math.abs(d) > 1e-4)) throw new Error(label + ' is sheared: its axes are not at right angles');
  const t = [w[12], w[13], w[14]]; // view translation is minus R^T t: dot each axis of the camera with t
  const x = -(w[0] * t[0] + w[1] * t[1] + w[2] * t[2]), y = -(w[4] * t[0] + w[5] * t[1] + w[6] * t[2]), z = -(w[8] * t[0] + w[9] * t[1] + w[10] * t[2]);
  return [w[0], w[4], w[8], 0, w[1], w[5], w[9], 0, w[2], w[6], w[10], 0, x, y, z, 1];
}
