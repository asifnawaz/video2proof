// Writes spin.glb: a cube that slides and turns for two seconds, a camera and a sun. No dependencies.
//   node examples/gltf/make_glb.mjs        then:   video2proof check examples/gltf/spin.glb
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const bin = [], views = [], accs = [];
const push = (typed, extra) => {
  while (bin.length % 4) bin.push(0);
  const bytes = new Uint8Array(typed.buffer, typed.byteOffset, typed.byteLength);
  views.push({ buffer: 0, byteOffset: bin.length, byteLength: bytes.length });
  bin.push(...bytes);
  accs.push({ bufferView: views.length - 1, ...extra });
  return accs.length - 1;
};
const P = new Float32Array([-1, -1, -1, 1, -1, -1, -1, 1, -1, 1, 1, -1, -1, -1, 1, 1, -1, 1, -1, 1, 1, 1, 1, 1]);
const I = new Uint16Array([0, 2, 3, 0, 3, 1, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 6, 7, 2, 7, 3, 0, 4, 6, 0, 6, 2, 1, 3, 7, 1, 7, 5]);
const pos = push(P, { componentType: 5126, count: 8, type: 'VEC3', min: [-1, -1, -1], max: [1, 1, 1] });
const idx = push(I, { componentType: 5123, count: 36, type: 'SCALAR' });
const times = push(new Float32Array([0, 1, 2]), { componentType: 5126, count: 3, type: 'SCALAR', min: [0], max: [2] });
const move = push(new Float32Array([-3, 0, 0, 0, 0.5, 0, 3, 0, 0]), { componentType: 5126, count: 3, type: 'VEC3' });
const s = Math.sin(Math.PI / 4), c = Math.cos(Math.PI / 4);
const turn = push(new Float32Array([0, 0, 0, 1, 0, s, 0, c, 0, 1, 0, 0]), { componentType: 5126, count: 3, type: 'VEC4' });
while (bin.length % 4) bin.push(0);

const doc = {
  asset: { version: '2.0', generator: 'video2proof example' },
  scene: 0, scenes: [{ nodes: [0, 1, 2] }],
  nodes: [
    { name: 'cube', mesh: 0 },
    { name: 'cam', camera: 0, translation: [0, 1, 9] },
    { name: 'sun', rotation: [-0.3826834, 0, 0, 0.9238795], extensions: { KHR_lights_punctual: { light: 0 } } },
  ],
  meshes: [{ name: 'cube', primitives: [{ attributes: { POSITION: pos }, indices: idx, material: 0 }] }],
  materials: [{ name: 'clay', pbrMetallicRoughness: { baseColorFactor: [0.8, 0.25, 0.15, 1], metallicFactor: 0 } }],
  cameras: [{ type: 'perspective', perspective: { yfov: 0.7, znear: 0.1, zfar: 100 } }],
  animations: [{ name: 'spin', samplers: [{ input: times, output: move, interpolation: 'LINEAR' }, { input: times, output: turn, interpolation: 'LINEAR' }],
    channels: [{ sampler: 0, target: { node: 0, path: 'translation' } }, { sampler: 1, target: { node: 0, path: 'rotation' } }] }],
  extensionsUsed: ['KHR_lights_punctual'],
  extensions: { KHR_lights_punctual: { lights: [{ type: 'directional', intensity: 3, color: [1, 1, 1] }] } },
  buffers: [{ byteLength: bin.length }], bufferViews: views, accessors: accs,
};
let json = JSON.stringify(doc);
while (json.length % 4) json += ' ';
const jb = new TextEncoder().encode(json), total = 12 + 8 + jb.length + 8 + bin.length;
const out = new Uint8Array(total), dv = new DataView(out.buffer);
dv.setUint32(0, 0x46546c67, true); dv.setUint32(4, 2, true); dv.setUint32(8, total, true);
dv.setUint32(12, jb.length, true); dv.setUint32(16, 0x4e4f534a, true); out.set(jb, 20);
dv.setUint32(20 + jb.length, bin.length, true); dv.setUint32(24 + jb.length, 0x004e4942, true); out.set(bin, 28 + jb.length);
const here = dirname(fileURLToPath(import.meta.url));
writeFileSync(join(here, 'spin.glb'), out);
console.log('wrote spin.glb,', total, 'bytes');
