// three.js recorder. No dependencies: it imports nothing and only reads the public shape of three.js objects
// (matrixWorld.elements, geometry.boundingBox, material.isMeshStandardMaterial, ...), so it runs in Node without a GPU.
//
//   const rec = new ThreeRecorder({ scene, camera, size: [1920, 1080], fps: 30, duration: 4 });
//   await rec.record((t) => { mixer.setTime(t); });      // or: rec.capture(t) after you posed the scene yourself
//   await rec.film().save('film.jsonl');
//
// It records the camera, every mesh as a node with its bounds (and its triangles up to a vertex budget), materials,
// textures (loaded or not), lights, skeletons, and for skinned or morphed meshes the bounds of the current pose.
// It does not record shader effects, post-processing or the pixels.
import { Film, NAME, frameCount } from './film.mjs';
import { invert, mul, transformBox, unionBox, viewFromWorld } from './mat4.mjs';

const TEXTURE_SLOTS = ['map', 'normalMap', 'bumpMap', 'roughnessMap', 'metalnessMap', 'emissiveMap', 'aoMap', 'alphaMap', 'lightMap', 'displacementMap', 'specularMap', 'matcap', 'gradientMap', 'clearcoatMap', 'transmissionMap'];
const MAX_NOTE_KEYS = 20;

const baseName = (s) => {
  if (typeof s !== 'string' || !s || s.startsWith('data:') || s.startsWith('blob:')) return null;
  const clean = s.split('#')[0].split('?')[0];
  return clean.split(/[\\/]/).pop() || null;
};
const srgbByte = (lin) => Math.round(255 * (lin <= 0.0031308 ? 12.92 * lin : 1.055 * Math.pow(lin, 1 / 2.4) - 0.055));
/** three.js colour to sRGB bytes. getHex gives sRGB under the default colour management. */
function rgb(c) {
  if (!c) return null;
  if (typeof c.getHex === 'function') { const h = c.getHex(); return [(h >> 16) & 255, (h >> 8) & 255, h & 255]; }
  if (typeof c.r === 'number') return [srgbByte(c.r), srgbByte(c.g), srgbByte(c.b)];
  return null;
}

export function textureLoaded(t) {
  const img = t && t.image;
  if (!img) return false;
  // a video element says width 0 and height 0 unless the attributes are set; its picture has videoWidth and videoHeight,
  // and there is a frame to draw from readyState 2 (HAVE_CURRENT_DATA) on
  if ('videoWidth' in img) return img.videoWidth > 0 && img.videoHeight > 0 && (img.readyState === undefined || img.readyState >= 2);
  if ('codedWidth' in img) return img.codedWidth > 0; // a VideoFrame; 0 after close()
  if (Array.isArray(img)) return img.length > 0 && img.every((i) => textureLoaded({ image: i }));
  if (img.complete === false) return false;
  if ('naturalWidth' in img && img.naturalWidth === 0) return false;
  if (img.data) return true;
  if (typeof img.width === 'number' && typeof img.height === 'number' && img.width === 0 && img.height === 0) return false;
  return true;
}

/** Shaders of the user's own: what they draw is not known from the fields of the material. */
const ownShader = (m) => !!(m.isShaderMaterial || m.isNodeMaterial || (typeof m.onBeforeCompile === 'function' && Object.prototype.hasOwnProperty.call(m, 'onBeforeCompile')));
/** Parts of the surface may not be drawn. An alpha test needs something that makes alpha differ from place to place. */
const hasHoles = (m) => !!(m.alphaTest > 0 && (m.map || m.alphaMap || m.vertexColors)) || m.alphaHash === true || m.stencilWrite === true || (Array.isArray(m.clippingPlanes) && m.clippingPlanes.length > 0) || m.colorWrite === false || m.wireframe === true;
/** Light that belongs to the material alone: a baked light map, or an environment map that is not the one of the scene. */
const hasOwnLight = (m) => !!(m.lightMap && (m.lightMapIntensity ?? 1) > 0) || !!(m.envMap && (m.isMeshStandardMaterial || m.isMeshPhysicalMaterial) && (m.envMapIntensity ?? 1) > 0) || !!(m.envMap && m.combine === 2 && (m.reflectivity ?? 1) > 0);

export class ThreeRecorder {
  /**
   * @param {object} o scene, camera, size [w,h], fps, duration; vertexBudget (default 4000: bigger meshes are recorded by
   *   bounds only); header (extra header fields); limits ({ boneName: { axis, twist_deg, swing_deg } }); rigs (default true);
   *   renderer (optional: its clippingPlanes cut every mesh, and a logarithmic depth buffer takes depth_bits out of the header);
   *   solids (names, or a function of the object: these meshes become solid boxes); cameraId; clipZ ('neg_one_one' for WebGL, 'zero_one' for WebGPU; read from camera.coordinateSystem when absent).
   */
  constructor(o) {
    if (!o || !o.scene || !o.camera || !Array.isArray(o.size)) throw new Error('ThreeRecorder needs scene, camera and size: [width, height]');
    Object.assign(this, { scene: o.scene, camera: o.camera, size: o.size, fps: o.fps, duration: o.duration });
    this.budget = o.vertexBudget ?? 4000;
    this.extraHeader = o.header || {};
    this.limits = o.limits || {};
    this.renderer = o.renderer || null;
    this.withRigs = o.rigs !== false;
    // solids: names (or a function of the object) of meshes that nothing may enter; they become "solid":"box" nodes
    this.isSolid = typeof o.solids === 'function' ? o.solids : Array.isArray(o.solids) ? (obj) => o.solids.includes(obj.name) : () => false;
    this.cameraId = o.cameraId || o.camera.name || 'main';
    this.clipZ = o.clipZ || (o.camera.reversedDepth === true ? 'reversed' : o.camera.coordinateSystem === 2001 ? 'zero_one' : 'neg_one_one');
    this.defs = [];
    this.samples = [];
    this.cutTimes = [];
    this.ids = new Map(); // object -> node id
    this.usedIds = new Set();
    this.meshIds = new Map(); // geometry -> mesh id
    this.materialIds = new Map(); // material or array -> id
    this.rigIds = new Map(); // skeleton -> id
    this.last = new Map(); // node id -> JSON of last state
    this.lastLights = null;
    this.lastRigs = new Map();
    this.shown = new Set();
    this.morphCache = new Map();
    this.notes = new Map();
    this.rigOrder = new Map();
  }

  note(t) { if (this.notes.size < MAX_NOTE_KEYS) this.notes.set(t, (this.notes.get(t) || 0) + 1); }

  /** Swap the camera from now on. A new id is a cut. */
  setCamera(camera, id) { this.camera = camera; this.cameraId = id || camera.name || 'cam' + this.samples.length; }
  cut(t) { this.cutTimes.push(t); }

  async record(seek) {
    const n = frameCount(this.fps, this.duration);
    for (let k = 0; k < n; k++) { const t = k / this.fps; await seek(t, k); this.capture(t); }
    return this;
  }

  film() {
    const h = { size: this.size, fps: this.fps, duration: this.duration, sampling: 'frames', delta: true, clip_z: this.clipZ, recorder: NAME + ' three', ...this.extraHeader };
    if (h.depth_bits && this.renderer && (this.renderer.capabilities?.logarithmicDepthBuffer || this.renderer.logarithmicDepthBuffer)) {
      delete h.depth_bits;
      this.note('a logarithmic depth buffer is not known to the format, so depth_bits was left out');
    }
    if (this.notes.size) h.ext = { ...(h.ext || {}), recorder_notes: [...this.notes].map(([t, n]) => t + ' (' + n + ' times)') };
    const f = new Film(h);
    for (const d of this.defs) f.define(d.type, d.line);
    for (const s of this.samples) f.sample(s.t, s.state);
    for (const c of this.cutTimes) f.cut(c);
    return f;
  }

  // ---------- one instant ----------
  capture(t) {
    const { scene, camera } = this;
    scene.updateMatrixWorld(true);
    if (camera.parent !== scene) camera.updateMatrixWorld(true);
    const state = {};
    state.camera = this._camera();
    const nodes = {}, rigs = {};
    const seen = new Set();
    const tested = this._layersTest();
    scene.traverse((o) => {
      if (!this._isNode(o)) return;
      const id = this._define(o);
      if (!id) return;
      seen.add(id);
      const st = this._nodeState(o, tested);
      const key = JSON.stringify(st);
      if (this.last.get(id) !== key) { this.last.set(id, key); nodes[id] = st; }
      if (this.withRigs && o.isSkinnedMesh && o.skeleton) {
        const rid = this._defineRig(o, id);
        const worlds = o.skeleton.bones.map((b) => Array.from(b.matrixWorld.elements));
        const order = this.rigOrder.get(rid), ordered = order.map((i) => worlds[i]);
        const rk = JSON.stringify(ordered);
        if (this.lastRigs.get(rid) !== rk) { this.lastRigs.set(rid, rk); rigs[rid] = ordered; }
      }
    });
    for (const id of this.shown) if (!seen.has(id) && this.last.get(id) !== 'gone') { this.last.set(id, 'gone'); nodes[id] = { world: Array.from({ length: 16 }, (_, i) => (i % 5 ? 0 : 1)), visible: false }; }
    for (const id of seen) this.shown.add(id);
    if (Object.keys(nodes).length) state.nodes = nodes;
    if (Object.keys(rigs).length) state.rigs = rigs;
    const lights = this._lights();
    const lk = JSON.stringify(lights);
    if (lk !== this.lastLights) { this.lastLights = lk; state.lights = lights; }
    this.samples.push({ t, state });
    return this;
  }

  _layersTest() {
    const c = this.camera;
    return c.layers && typeof c.layers.test === 'function' ? (o) => !o.layers || c.layers.test(o.layers) : () => true;
  }

  _camera() {
    const c = this.camera;
    if (!c.matrixWorld || !c.projectionMatrix) throw new Error('the camera has no matrixWorld or projectionMatrix: pass a three.js camera');
    const view = viewFromWorld(Array.from(c.matrixWorld.elements), 'camera "' + this.cameraId + '"');
    const out = { id: this.cameraId, view, proj: Array.from(c.projectionMatrix.elements), near: c.near, far: c.far };
    if (c.userData && c.userData.filmLens) out.lens = c.userData.filmLens; // { focus, focal_mm, f_number, sensor_height_mm }
    return out;
  }

  _isNode(o) { return !!(o.isMesh || o.isSkinnedMesh || o.isInstancedMesh || (o.isGroup && o.name && this._holdsMesh(o))); }
  _holdsMesh(g) { let yes = false; g.traverse((c) => { if (c !== g && (c.isMesh || c.isSkinnedMesh || c.isInstancedMesh)) yes = true; }); return yes; }

  _unique(base) {
    let id = base, n = 2;
    while (this.usedIds.has(id)) id = base + '#' + n++;
    this.usedIds.add(id);
    return id;
  }

  _define(o) {
    if (this.ids.has(o)) return this.ids.get(o);
    const geo = o.geometry;
    if (o.isGroup) { // a named group is a node that has no shape: a name to point at in the intent
      const gid = this._unique(o.name), gline = { id: gid }, gp = this._parentId(o);
      if (gp) gline.parent = gp;
      this.ids.set(o, gid); this.defs.push({ type: 'node', line: gline });
      return gid;
    }
    if (!geo) { this.ids.set(o, null); return null; }
    const id = this._unique(o.name || (o.isSkinnedMesh ? 'SkinnedMesh' : o.isInstancedMesh ? 'InstancedMesh' : 'Mesh'));
    this.ids.set(o, id);
    const line = { id };
    const parent = this._parentId(o);
    if (parent) line.parent = parent;
    const bb = this._geoBounds(geo);
    if (bb) line.bounds = bb;
    if (this.isSolid(o)) line.solid = 'box';
    const deforms = o.isSkinnedMesh || o.isInstancedMesh || this._hasMorph(o) || this._displacement(o.material) > 0;
    if (!deforms) {
      const mesh = this._defineMesh(geo);
      if (mesh) line.mesh = mesh;
    }
    const mat = this._defineMaterial(o.material);
    if (mat) line.material = mat;
    const push = this._displacement(o.material);
    if (push && line.bounds) line.bounds = line.bounds.map((p, i) => p.map((v) => v + (i ? push : -push)));
    this.defs.push({ type: 'node', line });
    return id;
  }

  _parentId(o) {
    for (let p = o.parent; p; p = p.parent) {
      if (this.ids.has(p) && this.ids.get(p)) return this.ids.get(p);
    }
    return null; // parents that are not meshes are not nodes: a group is only a transform
  }

  _geoBounds(geo) {
    if (!geo.boundingBox && typeof geo.computeBoundingBox === 'function') geo.computeBoundingBox();
    const b = geo.boundingBox;
    if (b && Number.isFinite(b.min.x) && Number.isFinite(b.max.x)) return [[b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]];
    return null;
  }

  /** The furthest a displacement map can move a vertex along its normal; the mesh is then not the drawn one. */
  _displacement(m) {
    return Math.max(0, ...(Array.isArray(m) ? m : m ? [m] : []).map((x) => (x.displacementMap ? Math.max(Math.abs(x.displacementBias ?? 0), Math.abs((x.displacementScale ?? 1) + (x.displacementBias ?? 0))) : 0)));
  }

  _hasMorph(o) { return !!(o.morphTargetInfluences && o.morphTargetInfluences.length && o.geometry.morphAttributes && o.geometry.morphAttributes.position); }

  _defineMesh(geo) {
    if (this.meshIds.has(geo)) return this.meshIds.get(geo);
    const pos = geo.attributes && geo.attributes.position;
    if (!pos || pos.count === 0 || pos.count > this.budget || (pos.itemSize || 3) < 3) { this.meshIds.set(geo, null); if (pos && pos.count > this.budget) this.note('a mesh over the vertex budget is recorded by its bounds only'); return null; }
    const id = this._unique('mesh:' + (geo.name || geo.type || 'geometry'));
    const positions = [];
    for (let i = 0; i < pos.count; i++) positions.push([pos.getX(i), pos.getY(i), pos.getZ(i)]);
    const triangles = [];
    const idx = geo.index, n = idx ? idx.count : pos.count;
    for (let i = 0; i + 2 < n; i += 3) triangles.push(idx ? [idx.getX(i), idx.getX(i + 1), idx.getX(i + 2)] : [i, i + 1, i + 2]);
    this.defs.push({ type: 'mesh', line: { id, positions, triangles } });
    this.meshIds.set(geo, id);
    return id;
  }

  _defineMaterial(m) {
    if (!m) return null;
    if (this.materialIds.has(m)) return this.materialIds.get(m);
    const list = Array.isArray(m) ? m : [m];
    const id = this._unique(list.map((x) => x.name || x.type || 'material').join('+'));
    const lit = list.some((x) => x.isMeshStandardMaterial || x.isMeshPhysicalMaterial || x.isMeshLambertMaterial || x.isMeshPhongMaterial || x.isMeshToonMaterial);
    const line = { id, lit };
    const first = list[0], col = rgb(first.color);
    if (col) line.color = [...col, first.transparent ? Math.min(1, Math.max(0, first.opacity ?? 1)) : 1];
    if (list.some((x) => (x.emissive && rgb(x.emissive) && rgb(x.emissive).some((v) => v > 0) && (x.emissiveIntensity ?? 1) > 0) || x.emissiveMap)) line.emissive = true;
    if (list.some((x) => x.transparent || x.transmission > 0)) line.transparent = true;
    if (list.some((x) => x.side === 2)) line.double_sided = true;
    if (list.some((x) => x.polygonOffset)) line.depth_offset = true;
    if (list.some((x) => x.depthTest === false)) line.depth_test = false;
    // without a depth test WebGL writes no depth either
    if (list.some((x) => x.depthWrite === false || x.depthTest === false)) line.depth_write = false;
    if (list.some(hasHoles) || this.renderer?.clippingPlanes?.length > 0) line.holes = true;
    if (list.some(hasOwnLight)) line.own_light = true;
    if (list.some(ownShader)) { line.inexact = true; this.note('a material with a shader of its own: what it draws is not known'); }
    const textures = [];
    for (const x of list) for (const slot of TEXTURE_SLOTS) {
      const tex = x[slot];
      if (!tex) continue;
      const img = tex.image && !Array.isArray(tex.image) ? tex.image : null;
      const name = tex.name || baseName(img && (img.currentSrc || img.src)) || slot;
      textures.push({ slot, name, loaded: textureLoaded(tex) });
    }
    if (textures.length) line.textures = textures;
    this.defs.push({ type: 'material', line });
    this.materialIds.set(m, id);
    return id;
  }

  _nodeState(o, tested) {
    let visible = !!o.visible && tested(o);
    for (let p = o.parent; p && visible; p = p.parent) if (!p.visible) visible = false;
    const st = { world: Array.from(o.matrixWorld.elements) };
    if (!visible) st.visible = false;
    if (o.isGroup) return visible ? st : { ...st, visible: false };
    const ms = Array.isArray(o.material) ? o.material : o.material ? [o.material] : [];
    if (ms.length && ms.every((m) => m.transparent)) { const op = Math.min(...ms.map((m) => m.opacity ?? 1)); if (op < 1) st.opacity = Math.max(0, op); }
    const bb = this._dynamicBounds(o);
    if (bb) { const push = this._displacement(o.material); st.bounds = push ? bb.map((p, i) => p.map((v) => v + (i ? push : -push))) : bb; st.deformed = true; }
    return st;
  }

  /** Bounds of the current pose for skinned, morphed and instanced meshes; null for rigid meshes. */
  _dynamicBounds(o) {
    const geo = o.geometry;
    let box = null, dyn = false;
    if (o.isInstancedMesh && o.instanceMatrix) {
      const g = this._geoBounds(geo);
      if (g) {
        const a = o.instanceMatrix.array, n = o.count ?? o.instanceMatrix.count;
        for (let i = 0; i < n; i++) box = unionBox(box, transformBox(Array.from(a.subarray ? a.subarray(i * 16, i * 16 + 16) : a.slice(i * 16, i * 16 + 16)), g));
      }
      dyn = true;
    }
    if (o.isSkinnedMesh) {
      dyn = true;
      let sk = null;
      if (typeof o.computeBoundingBox === 'function' && o.skeleton) {
        if (typeof o.skeleton.update === 'function') o.skeleton.update();
        o.computeBoundingBox();
        const b = o.boundingBox;
        if (b && Number.isFinite(b.min.x)) sk = [[b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]];
      }
      if (!sk) sk = this._skinHull(o);
      box = unionBox(box, sk);
    }
    if (this._hasMorph(o)) {
      dyn = true;
      const base = box || this._geoBounds(geo);
      box = base ? this._morphBounds(o, base) : base;
    }
    return dyn ? box : null;
  }

  /** Conservative: every skinned vertex is a convex mix of its bones, so it lies in the union of the bind box moved by each bone. */
  _skinHull(o) {
    const g = this._geoBounds(o.geometry), sk = o.skeleton;
    if (!g || !sk) return g;
    this.note('skinned bounds from the bone hull (looser than the true bounds)');
    const bindInv = Array.from((o.bindMatrixInverse || { elements: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] }).elements);
    const bind = Array.from((o.bindMatrix || { elements: bindInv }).elements);
    const meshInv = invert(Array.from(o.matrixWorld.elements)) || bindInv;
    let box = null;
    sk.bones.forEach((b, i) => {
      const m = mul(meshInv, mul(Array.from(b.matrixWorld.elements), mul(Array.from(sk.boneInverses[i].elements), bind)));
      box = unionBox(box, transformBox(m, g));
    });
    return box;
  }

  _morphBounds(o, base) {
    const geo = o.geometry, infl = o.morphTargetInfluences, targets = geo.morphAttributes.position;
    let cache = this.morphCache.get(geo);
    if (!cache) {
      cache = targets.map((attr) => {
        const m = [0, 0, 0], rel = geo.morphTargetsRelative, pos = geo.attributes.position;
        for (let i = 0; i < attr.count; i++) {
          for (let k = 0; k < 3; k++) {
            const v = k === 0 ? attr.getX(i) : k === 1 ? attr.getY(i) : attr.getZ(i);
            const b = k === 0 ? pos.getX(i) : k === 1 ? pos.getY(i) : pos.getZ(i);
            m[k] = Math.max(m[k], Math.abs(rel ? v : v - b));
          }
        }
        return m;
      });
      this.morphCache.set(geo, cache);
    }
    const grow = [0, 0, 0];
    cache.forEach((m, i) => { const w = Math.abs(infl[i] || 0); for (let k = 0; k < 3; k++) grow[k] += w * m[k]; });
    return [[base[0][0] - grow[0], base[0][1] - grow[1], base[0][2] - grow[2]], [base[1][0] + grow[0], base[1][1] + grow[1], base[1][2] + grow[2]]];
  }

  _defineRig(o, nodeId) {
    const sk = o.skeleton;
    if (this.rigIds.has(sk)) return this.rigIds.get(sk);
    const rid = this._unique(nodeId + ':rig');
    const bones = sk.bones, set = new Set(bones);
    const parentOf = (b) => { for (let p = b.parent; p; p = p.parent) if (set.has(p)) return p; return null; };
    // parents before children
    const order = [], placed = new Set();
    const place = (b) => { if (placed.has(b)) return; const p = parentOf(b); if (p) place(p); placed.add(b); order.push(b); };
    bones.forEach(place);
    const index = new Map(order.map((b, i) => [b, i]));
    const bindWorld = (b) => invert(Array.from(sk.boneInverses[bones.indexOf(b)].elements)) || [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
    const joints = order.map((b) => {
      const p = parentOf(b), w = bindWorld(b);
      const j = { name: b.name || 'bone' + bones.indexOf(b) };
      if (p) { j.parent = index.get(p); j.rest = mul(invert(bindWorld(p)), w); } else j.rest = w;
      const lim = this.limits[j.name];
      if (lim) j.limit = lim;
      return j;
    });
    const names = new Set();
    for (const j of joints) { while (names.has(j.name)) j.name += '_'; names.add(j.name); }
    this.defs.push({ type: 'rig', line: { id: rid, joints } });
    this.rigIds.set(sk, rid);
    this.rigOrder.set(rid, order.map((b) => bones.indexOf(b)));
    return rid;
  }

  _lights() {
    const out = [], used = new Set();
    this.scene.traverse((o) => {
      if (!o.isLight) return;
      for (let p = o; p; p = p.parent) if (p.visible === false) return; // a light in a hidden group is off
      const kind = o.isAmbientLight || o.isHemisphereLight ? 'ambient' : o.isDirectionalLight ? 'directional' : o.isPointLight ? 'point' : o.isSpotLight ? 'spot' : o.isRectAreaLight ? 'area' : o.isLightProbe ? 'environment' : null;
      if (!kind) { this.note('a light of an unknown kind was left out'); return; }
      let id = o.name || o.type || 'light', n = 2; const base = id;
      while (used.has(id)) id = base + '#' + n++;
      used.add(id);
      const l = { id, kind, intensity: o.intensity ?? 1 };
      let c = rgb(o.color);
      const ground = o.isHemisphereLight ? rgb(o.groundColor) : null; // the brighter of sky and ground, channel by channel
      if (c && ground) c = c.map((v, i) => Math.max(v, ground[i]));
      if (c) l.color = c.map((v) => v / 255);
      if (kind !== 'ambient' && kind !== 'environment') l.world = Array.from(o.matrixWorld.elements);
      if (o.distance > 0) l.range = o.distance;
      out.push(l);
    });
    const env = this.scene.environment;
    if (env) out.push({ id: 'environment', kind: 'environment', intensity: this.scene.environmentIntensity ?? 1 });
    return out;
  }
}
