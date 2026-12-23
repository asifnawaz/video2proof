// A tiny stand-in with the public shape of three.js objects the recorder reads. Used when three.js is not installed.
const ident = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const mulc = (a, b) => { const o = new Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3]; return o; };

export class Object3D {
  constructor(name = '') { this.name = name; this.children = []; this.parent = null; this.position = { x: 0, y: 0, z: 0 }; this.rotationY = 0; this.scale = { x: 1, y: 1, z: 1 }; this.visible = true; this.matrixWorld = { elements: ident() }; }
  add(c) { c.parent = this; this.children.push(c); return this; }
  updateMatrixWorld() {
    const c = Math.cos(this.rotationY), s = Math.sin(this.rotationY), { x, y, z } = this.position, k = this.scale;
    const local = [c * k.x, 0, -s * k.x, 0, 0, k.y, 0, 0, s * k.z, 0, c * k.z, 0, x, y, z, 1];
    this.matrixWorld.elements = this.parent ? mulc(this.parent.matrixWorld.elements, local) : local;
    this.children.forEach((ch) => ch.updateMatrixWorld());
  }
  traverse(fn) { fn(this); this.children.forEach((c) => c.traverse(fn)); }
}
export class Group extends Object3D { get isGroup() { return true; } }
export class Scene extends Object3D { constructor() { super('scene'); this.isScene = true; this.environment = null; } }

export function boxGeometry(w = 1, h = 1, d = 1) {
  const pos = [];
  for (let i = 0; i < 8; i++) pos.push([i & 1 ? w / 2 : -w / 2, i & 2 ? h / 2 : -h / 2, i & 4 ? d / 2 : -d / 2]);
  const tri = [[0, 2, 3], [0, 3, 1], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3], [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5]].flat();
  const attr = (k) => ({ count: 8, itemSize: 3, getX: (i) => pos[i][0], getY: (i) => pos[i][1], getZ: (i) => pos[i][2] });
  return {
    type: 'BoxGeometry', attributes: { position: attr() }, index: { count: tri.length, getX: (i) => tri[i] },
    boundingBox: null,
    computeBoundingBox() { this.boundingBox = { min: { x: -w / 2, y: -h / 2, z: -d / 2 }, max: { x: w / 2, y: h / 2, z: d / 2 } }; },
  };
}
export class Mesh extends Object3D {
  constructor(geometry, material, name) { super(name); this.geometry = geometry; this.material = material; this.isMesh = true; }
}
export const color = (hex) => ({ getHex: () => hex });
export function standard(hex, extra = {}) { return { isMeshStandardMaterial: true, type: 'MeshStandardMaterial', color: color(hex), opacity: 1, transparent: false, side: 0, emissive: color(0), emissiveIntensity: 1, ...extra }; }
export function basic(hex, extra = {}) { return { isMeshBasicMaterial: true, type: 'MeshBasicMaterial', color: color(hex), opacity: 1, transparent: false, side: 0, ...extra }; }
export class Light extends Object3D { constructor(kind, intensity = 1, name = '') { super(name); this.isLight = true; this['is' + kind] = true; this.intensity = intensity; this.color = color(0xffffff); } }
export class PerspectiveCamera extends Object3D {
  constructor(fov = 50, aspect = 16 / 9, near = 0.1, far = 100) {
    super('cam'); this.isCamera = true; this.near = near; this.far = far; this.layers = null;
    const f = 1 / Math.tan((fov * Math.PI) / 360);
    this.projectionMatrix = { elements: [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0] };
  }
}
