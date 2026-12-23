import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { ThreeRecorder, textureLoaded } from '../three.mjs';
import * as S from './standin.mjs';

// VIDEO2PROOF_BIN: path of a built video2proof binary; with it every film below is also read by the real reader.
const BIN = process.env.VIDEO2PROOF_BIN;
function reader(film, name) {
  if (!BIN) return null;
  const f = join(mkdtempSync(join(tmpdir(), 'fl-')), name + '.jsonl'); writeFileSync(f, film.toJSONL());
  const r = spawnSync(BIN, ['check', f, '--format', 'json'], { encoding: 'utf8' });
  assert.notEqual(r.status, 2, name + ': the reader refused the film: ' + r.stderr + r.stdout);
  assert.notEqual(r.status, 3, name + ': internal error: ' + r.stderr);
  return r;
}

function scene() {
  const sc = new S.Scene(), cam = new S.PerspectiveCamera(50, 16 / 9, 0.1, 100);
  cam.position.z = 8; cam.updateMatrixWorld();
  const hero = new S.Mesh(S.boxGeometry(2, 2, 2), S.standard(0xc8785a, { map: { name: 'clay.png', image: { complete: false, naturalWidth: 0 } } }), 'hero');
  const wall = new S.Mesh(S.boxGeometry(8, 3, 0.2), S.basic(0xdddddd), 'wall'); wall.position.z = -3;
  const grp = new S.Group('stage'); grp.add(hero); sc.add(grp); sc.add(wall);
  sc.add(new S.Light('DirectionalLight', 3, 'sun'));
  return { sc, cam, hero, wall, grp };
}

test('good: nodes, bounds, meshes, materials, a missing texture, lights and the camera are recorded', async () => {
  const { sc, cam, hero } = scene();
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [1920, 1080], fps: 10, duration: 0.5 });
  await rec.record((t) => { hero.position.x = t * 4; hero.rotationY = t; });
  const f = rec.film(), L = f.lines();
  assert.equal(L[0].delta, true); assert.equal(L[0].clip_z, 'neg_one_one');
  const node = L.find((l) => l.type === 'node' && l.id === 'hero');
  assert.deepEqual(node.bounds, [[-1, -1, -1], [1, 1, 1]]); assert.equal(node.parent, 'stage'); assert.ok(node.mesh);
  assert.deepEqual(L.find((l) => l.id === 'stage'), { type: 'node', id: 'stage' });
  const mat = L.find((l) => l.type === 'material' && l.id === 'MeshStandardMaterial');
  assert.equal(mat.lit, true); assert.deepEqual(mat.color, [200, 120, 90, 1]); assert.deepEqual(mat.textures, [{ slot: 'map', name: 'clay.png', loaded: false }]);
  assert.equal(L.find((l) => l.type === 'material' && l.id === 'MeshBasicMaterial').lit, false);
  const samples = L.filter((l) => l.type === 'sample');
  assert.equal(samples.length, 5); assert.equal(L.at(-1).samples, 5);
  assert.deepEqual(samples[0].lights.map((l) => l.kind), ['directional']);
  assert.equal(samples[1].lights, undefined, 'lights that did not change are not written again (delta)');
  assert.equal(samples[1].nodes.wall, undefined, 'a node that did not move is not written again');
  assert.ok(Math.abs(samples[2].nodes.hero.world[12] - 0.8) < 1e-9);
  assert.deepEqual(samples[0].camera.view.slice(12, 15).map((v) => v + 0), [0, 0, -8]);
  reader(f, 'three-basic');
});

test('good: a hidden parent hides the child, and a removed object gets one visible:false', async () => {
  const { sc, cam, hero, grp } = scene();
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [640, 360], fps: 10, duration: 0.3 });
  rec.capture(0); grp.visible = false; rec.capture(0.1); sc.children = sc.children.filter((c) => c.name !== 'wall'); rec.capture(0.2);
  const s = rec.film().lines().filter((l) => l.type === 'sample');
  assert.equal(s[1].nodes.hero.visible, false); assert.equal(s[2].nodes.wall.visible, false); assert.equal(s[2].nodes.hero, undefined);
  void hero;
});

test('good: a mesh over the vertex budget is recorded by its bounds only, and the note says so', () => {
  const { sc, cam } = scene();
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [640, 360], fps: 10, duration: 0.1, vertexBudget: 4 }); rec.capture(0);
  const f = rec.film(), L = f.lines();
  assert.equal(L.filter((l) => l.type === 'mesh').length, 0); assert.ok(L.find((l) => l.id === 'hero').bounds);
  assert.ok(L[0].ext.recorder_notes[0].includes('vertex budget'));
  reader(f, 'three-budget');
});

test('bad: a camera with scale is refused with the repair, not written as a film the reader would refuse', () => {
  const { sc, cam } = scene(); cam.scale.x = 2; cam.updateMatrixWorld();
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [640, 360], fps: 10, duration: 0.1 });
  assert.throws(() => rec.capture(0), /scale.*remove the scale/s);
});

test('good: morph targets widen the bounds by the sum of |weight| times the largest offset; skinned bounds come from the mesh', () => {
  const geo = S.boxGeometry(2, 2, 2); geo.morphTargetsRelative = true;
  const off = { count: 8, getX: () => 0.5, getY: () => 0, getZ: () => -1 }; geo.morphAttributes = { position: [off, off] };
  const m = new S.Mesh(geo, S.standard(0x808080), 'blob'); m.morphTargetInfluences = [0.5, -0.25];
  const sc = new S.Scene(); sc.add(m); sc.add(new S.Light('AmbientLight')); const cam = new S.PerspectiveCamera(); cam.position.z = 9; cam.updateMatrixWorld();
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [640, 360], fps: 10, duration: 0.1 }); rec.capture(0);
  const st = rec.film().lines().find((l) => l.type === 'sample').nodes.blob;
  assert.equal(st.deformed, true);
  assert.deepEqual(st.bounds, [[-1.375, -1, -1.75], [1.375, 1, 1.75]]);
  const node = rec.film().lines().find((l) => l.type === 'node' && l.id === 'blob'); assert.equal(node.mesh, undefined, 'a morphing mesh is not written as a fixed mesh');
  reader(rec.film(), 'three-morph');
});

test('good: instanced meshes record the union of the instances as the bounds of the pose', () => {
  const inst = new S.Mesh(S.boxGeometry(1, 1, 1), S.standard(0x909090), 'rocks'); inst.isInstancedMesh = true; inst.count = 2;
  const a = new Float32Array(32); a.set([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]); a.set([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 10, 0, 0, 1], 16);
  inst.instanceMatrix = { array: a, count: 2 };
  const sc = new S.Scene(); sc.add(inst); const cam = new S.PerspectiveCamera(); cam.position.z = 30; cam.updateMatrixWorld();
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [640, 360], fps: 10, duration: 0.1 }); rec.capture(0);
  assert.deepEqual(rec.film().lines().find((l) => l.type === 'sample').nodes.rocks.bounds, [[-0.5, -0.5, -0.5], [10.5, 0.5, 0.5]]);
});

test('good: solids are written as solid boxes', () => {
  const { sc, cam } = scene();
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [64, 36], fps: 10, duration: 0.1, solids: ['wall'] }); rec.capture(0);
  const L = rec.film().lines();
  assert.equal(L.find((l) => l.id === 'wall').solid, 'box'); assert.equal(L.find((l) => l.id === 'hero').solid, undefined);
});

test('good: WebGPU cameras give clip_z zero_one', () => {
  const { sc, cam } = scene(); cam.coordinateSystem = 2001;
  assert.equal(new ThreeRecorder({ scene: sc, camera: cam, size: [64, 36], fps: 10, duration: 0.1 }).film().lines()[0].clip_z, 'zero_one');
});

test('good and bad: a texture is loaded when there is a picture to draw, whatever kind of image it is', () => {
  const video = (o) => ({ image: { width: 0, height: 0, videoWidth: 1280, videoHeight: 720, readyState: 4, ...o } });
  assert.equal(textureLoaded(video({})), true, 'a playing video element has width 0 unless the attribute is set');
  assert.equal(textureLoaded(video({ readyState: 1 })), false, 'only its size is known: no frame yet');
  assert.equal(textureLoaded(video({ videoWidth: 0, videoHeight: 0, readyState: 0 })), false);
  assert.equal(textureLoaded({ image: { codedWidth: 640, codedHeight: 360 } }), true, 'a VideoFrame');
  assert.equal(textureLoaded({ image: { width: 0, height: 0 } }), false, 'an empty canvas');
  assert.equal(textureLoaded({ image: { width: 4, height: 4, data: new Uint8Array(64) } }), true);
  assert.equal(textureLoaded({ image: { complete: true, naturalWidth: 0, width: 0, height: 0 } }), false, 'a broken picture');
  assert.equal(textureLoaded({ image: null }), false);
});

test('good: what the depth buffer and the light of a material need is written, and a plain material stays short', () => {
  const written = (extra, options = {}) => {
    const { sc, cam, hero } = scene(); hero.material = S.standard(0x808080, extra);
    const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [64, 36], fps: 10, duration: 0.1, ...options }); rec.capture(0);
    reader(rec.film(), 'three-material');
    const { type, id, lit, color, textures, ...rest } = rec.film().lines().find((l) => l.type === 'material' && l.id === 'MeshStandardMaterial');
    return rest;
  };
  const pic = { image: { width: 4, height: 4 } };
  assert.deepEqual(written({}), {});
  assert.deepEqual(written({ depthTest: true, depthWrite: true, alphaTest: 0, clippingPlanes: null, onBeforeCompile: undefined }), {});
  assert.deepEqual(written({ depthTest: false }), { depth_test: false, depth_write: false });
  assert.deepEqual(written({ depthWrite: false }), { depth_write: false });
  assert.deepEqual(written({ alphaTest: 0.5, map: pic }), { holes: true });
  assert.deepEqual(written({ alphaTest: 0.5 }), {}, 'nothing makes alpha differ, so nothing is cut');
  assert.deepEqual(written({ alphaHash: true }), { holes: true });
  assert.deepEqual(written({ clippingPlanes: [{}] }), { holes: true });
  assert.deepEqual(written({}, { renderer: { clippingPlanes: [{}] } }), { holes: true });
  assert.deepEqual(written({ envMap: pic }), { own_light: true });
  assert.deepEqual(written({ envMap: pic, envMapIntensity: 0 }), {});
  assert.deepEqual(written({ lightMap: pic }), { own_light: true });
  assert.deepEqual(written({ transmission: 1 }), { transparent: true });
  assert.deepEqual(written({ onBeforeCompile() {} }), { inexact: true });
});

test('good: a displacement map widens the bounds, and the mesh is not given as the drawn one', () => {
  const { sc, cam, hero } = scene(); hero.material = S.standard(0x808080, { displacementMap: { image: { width: 4, height: 4 } }, displacementScale: 0.5, displacementBias: -0.1 });
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [64, 36], fps: 10, duration: 0.1 }); rec.capture(0);
  const node = rec.film().lines().find((l) => l.type === 'node' && l.id === 'hero');
  assert.deepEqual(node.bounds, [[-1.4, -1.4, -1.4], [1.4, 1.4, 1.4]]); assert.equal(node.mesh, undefined);
  reader(rec.film(), 'three-displaced');
});

test('good: a light in a hidden group is off, and a hemisphere light shines with its ground colour too', () => {
  const { sc, cam } = scene(); const g = new S.Group('lamps'), sky = new S.Light('HemisphereLight', 1, 'sky');
  g.add(new S.Light('PointLight', 9, 'bulb')); sc.add(g); sky.color = S.color(0); sky.groundColor = S.color(0x00ff00); sc.add(sky);
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [64, 36], fps: 10, duration: 0.2 }); rec.capture(0); g.visible = false; rec.capture(0.1);
  const s = rec.film().lines().filter((l) => l.type === 'sample');
  assert.deepEqual(s[0].lights.map((l) => l.id), ['sun', 'bulb', 'sky']); assert.deepEqual(s[1].lights.map((l) => l.id), ['sun', 'sky']);
  assert.deepEqual(s[0].lights[2].color, [0, 1, 0]);
});

test('good: a logarithmic depth buffer takes depth_bits out of the header and says so', () => {
  const { sc, cam } = scene();
  const f = new ThreeRecorder({ scene: sc, camera: cam, size: [64, 36], fps: 10, duration: 0.1, header: { depth_bits: 24 }, renderer: { capabilities: { logarithmicDepthBuffer: true } } }).film();
  assert.equal(f.header.depth_bits, undefined); assert.match(f.header.ext.recorder_notes[0], /logarithmic/);
});

// ---------- the real three.js, when a path is given ----------
const REAL = process.env.VIDEO2PROOF_THREE;
test('real three.js: light, depth and holes of real materials lead to the right verdict', { skip: !REAL || !BIN }, async () => {
  const T = await import(REAL);
  const pic = () => { const t = new T.DataTexture(new Uint8Array(64).fill(200), 4, 4); t.needsUpdate = true; return t; };
  const verdicts = (build, seek = () => {}, duration = 1) => {
    const sc = new T.Scene(), cam = new T.PerspectiveCamera(50, 16 / 9, 0.1, 100); cam.position.set(0, 0, 8); cam.updateMatrixWorld();
    const intent = build(sc) || {};
    const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [1280, 720], fps: 10, duration, header: { depth_bits: 24 } });
    for (let k = 0; k < duration * 10; k++) { seek(k / 10, sc); rec.capture(k / 10); }
    const r = JSON.parse(reader(rec.film().intent(intent), 'three-verdict').stdout);
    return Object.fromEntries(r.checks.map((c) => [c.id, c.verdict]));
  };
  const put = (sc, name, geo, mat, z = 0) => { const m = new T.Mesh(geo, mat); m.name = name; m.position.z = z; sc.add(m); return m; };
  const cube = () => new T.BoxGeometry(2, 2, 2), plane = (w) => new T.PlaneGeometry(w, w);
  const lit = (o) => (sc) => { put(sc, 'thing', cube(), new T.MeshStandardMaterial(o())); };
  assert.equal(verdicts(lit(() => ({})))['light.none'], 'FAIL', 'no light at all');
  assert.equal(verdicts(lit(() => ({ envMap: pic() })))['light.none'], 'SKIP', 'its own environment map');
  assert.equal(verdicts(lit(() => ({ lightMap: pic() })))['light.none'], 'SKIP', 'a baked light map');
  const rise = (sc) => { lit(() => ({}))(sc); const l = new T.DirectionalLight(0xffffff, 0); l.name = 'sun'; sc.add(l); };
  assert.equal(verdicts(rise, (t, sc) => { sc.getObjectByName('sun').intensity = Math.max(0, t - 0.5); }, 2)['light.none'], 'PASS', 'it starts dark and lights up');
  const decal = (wall, on) => (sc) => { put(sc, 'wall', plane(6), new T.MeshBasicMaterial({ color: 0x888888, ...wall })); const d = put(sc, 'decal', plane(2), new T.MeshBasicMaterial({ color: 0xff0000, ...on })); d.renderOrder = 1; };
  assert.equal(verdicts(decal({}, {}))['depth.fight'], 'FAIL', 'two plain planes in one place');
  assert.equal(verdicts(decal({}, { depthTest: false }))['depth.fight'], 'SKIP');
  assert.equal(verdicts(decal({ depthWrite: false }, {}))['depth.fight'], 'UNSURE');
  const behind = (cover, own = {}) => (sc) => { put(sc, 'hero', cube(), new T.MeshBasicMaterial({ color: 0x00ff00, ...own })); put(sc, 'cover', plane(6), new T.MeshBasicMaterial({ color: 0x336633, ...cover }), 3); return { subjects: [{ of: 'node:hero', min_visible: 0.5 }] }; };
  assert.equal(verdicts(behind({}))['view.hidden'], 'FAIL', 'a plain wall in front');
  assert.equal(verdicts(behind({ alphaTest: 0.5, map: pic() }))['view.hidden'], 'UNSURE', 'leaves');
  assert.equal(verdicts(behind({ clippingPlanes: [new T.Plane(new T.Vector3(1, 0, 0), 0)] }))['view.hidden'], 'UNSURE', 'cut away');
  assert.equal(verdicts(behind({}, { depthTest: false }))['view.hidden'], 'UNSURE', 'drawn on top');
});

test('real three.js (VIDEO2PROOF_THREE=path/to/three.module.js): a skinned, morphed, instanced scene gives a film the reader accepts', { skip: !REAL }, async () => {
  const T = await import(REAL);
  const sc = new T.Scene(), cam = new T.PerspectiveCamera(50, 16 / 9, 0.1, 100); cam.position.set(0, 1, 8); cam.updateMatrixWorld();
  const box = new T.Mesh(new T.BoxGeometry(2, 2, 2), new T.MeshStandardMaterial({ color: 0xc8785a })); box.name = 'box'; box.position.y = 1; sc.add(box);
  const g = new T.BoxGeometry(1, 1, 1, 1, 2, 1); const pos = g.attributes.position, si = [], sw = [];
  for (let i = 0; i < pos.count; i++) { const hi = pos.getY(i) > 0 ? 1 : 0; si.push(hi, 0, 0, 0); sw.push(1, 0, 0, 0); }
  g.setAttribute('skinIndex', new T.Uint16BufferAttribute(si, 4)); g.setAttribute('skinWeight', new T.Float32BufferAttribute(sw, 4));
  const b0 = new T.Bone(), b1 = new T.Bone(); b0.name = 'hip'; b1.name = 'head'; b1.position.y = 0.5; b0.add(b1);
  const skin = new T.SkinnedMesh(g, new T.MeshStandardMaterial({ color: 0x5588cc })); skin.name = 'worm'; skin.add(b0); skin.bind(new T.Skeleton([b0, b1])); skin.position.x = -3; sc.add(skin);
  const m = new T.Mesh(new T.BoxGeometry(1, 1, 1), new T.MeshStandardMaterial({ color: 0x99aa33 })); m.name = 'blob';
  m.geometry.morphAttributes.position = [new T.Float32BufferAttribute(new Float32Array(24).fill(0.25), 3)]; m.updateMorphTargets(); m.morphTargetInfluences[0] = 0; m.position.x = 3; sc.add(m);
  const im = new T.InstancedMesh(new T.BoxGeometry(0.2, 0.2, 0.2), new T.MeshBasicMaterial({ color: 0xffffff }), 3); im.name = 'dust';
  const d = new T.Object3D(); for (let i = 0; i < 3; i++) { d.position.set(i, 3, 0); d.updateMatrix(); im.setMatrixAt(i, d.matrix); } sc.add(im);
  sc.add(new T.DirectionalLight(0xffffff, 3)); sc.add(new T.AmbientLight(0xffffff, 0.3));
  const rec = new ThreeRecorder({ scene: sc, camera: cam, size: [1280, 720], fps: 10, duration: 1 });
  await rec.record((t) => { b1.rotation.z = Math.sin(t * 6) * 0.8; m.morphTargetInfluences[0] = t; box.rotation.y = t * 2; });
  const f = rec.film(), L = f.lines();
  assert.ok(L.find((l) => l.type === 'rig'), 'a rig for the skinned mesh');
  const smp = L.filter((l) => l.type === 'sample');
  assert.equal(smp.length, 10);
  assert.ok(smp[9].nodes.worm.deformed && smp[9].nodes.blob.deformed && smp[0].nodes.dust.bounds[1][0] > 2);
  assert.ok(smp[9].nodes.blob.bounds[1][0] > smp[0].nodes.blob.bounds[1][0], 'the morph widens the bounds');
  const r = reader(f, 'three-real');
  if (r) writeFileSync(process.env.VIDEO2PROOF_OUT || join(tmpdir(), 'three-real.jsonl'), f.toJSONL());
});
