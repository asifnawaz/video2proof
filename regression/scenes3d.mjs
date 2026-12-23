// Small 3D films that people really make, and the same kinds with one fault planted in each. make.mjs records them in a
// browser with three.js. make(renderer) gives { s: scene, cam: camera, seek(t) }.
const cl = (x) => Math.max(0, Math.min(1, x)),
  sm = (x) => {
    x = cl(x);
    return x * x * (3 - 2 * x);
  };
const D = 16 / 9;
let T, A; // three.js and two of its addons
export const use = (three, addons) => {
  T = three;
  A = addons;
};
const std = (c, o = {}) => new T.MeshStandardMaterial({ color: c, ...o });
const box = (n, w, h, d, c, x, y, z, o) => {
  const m = new T.Mesh(new T.BoxGeometry(w, h, d), c.isMaterial ? c : std(c, o));
  m.position.set(x, y, z);
  m.name = n;
  return m;
};
const ball = (n, r, c, x, y, z, o) => {
  const m = new T.Mesh(new T.SphereGeometry(r, 24, 16), c.isMaterial ? c : std(c, o));
  m.position.set(x, y, z);
  m.name = n;
  return m;
};
const plane = (n, w, h, c, x, y, z, o) => {
  const m = new T.Mesh(new T.PlaneGeometry(w, h), c.isMaterial ? c : std(c, o));
  m.rotation.x = -Math.PI / 2;
  m.position.set(x, y, z);
  m.name = n;
  return m;
};
const base = (o = {}) => {
  const s = new T.Scene();
  s.background = new T.Color(o.bg || '#9cc');
  if (o.light !== false) {
    const l = new T.DirectionalLight('#fff', 3);
    l.position.set(4, 8, 5);
    s.add(l, new T.HemisphereLight('#fff', '#665', 0.8));
  }
  const cam = new T.PerspectiveCamera(o.fov || 40, D, o.near || 0.1, o.far || 100);
  return { s, cam };
};
const envmap = (r) => new T.PMREMGenerator(r).fromScene(new A.RoomEnvironment(), 0.04).texture;
const ctex = (txt) => {
  const c = document.createElement('canvas');
  c.width = 512;
  c.height = 256;
  const x = c.getContext('2d');
  x.fillStyle = '#fff';
  x.fillRect(0, 0, 512, 256);
  x.fillStyle = '#111';
  x.font = '80px sans-serif';
  x.fillText(txt, 40, 150);
  const t = new T.CanvasTexture(c);
  t.colorSpace = T.SRGBColorSpace;
  return t;
};

// a skinned person: hips, thigh, shin, foot, spine, arm, hand; planar inverse kinematics
function person(s, bad = {}) {
  const b = {};
  const mk = (n, p, x, y, z) => {
    const o = new T.Bone();
    o.name = n;
    o.position.set(x, y, z);
    if (p) b[p].add(o);
    b[n] = o;
    return o;
  };
  mk('hips', null, 0, 1, 0);
  for (const [k, x] of [
    ['L', 0.12],
    ['R', -0.12],
  ]) {
    mk('thigh' + k, 'hips', x, 0, 0);
    mk('shin' + k, 'thigh' + k, 0, -0.46, 0);
    mk('foot' + k, 'shin' + k, 0, -0.46, 0);
  }
  mk('spine', 'hips', 0, 0.1, 0);
  mk('head', 'spine', 0, 0.6, 0);
  for (const [k, x] of [
    ['L', 0.24],
    ['R', -0.24],
  ]) {
    mk('arm' + k, 'spine', x, 0.45, 0);
    mk('fore' + k, 'arm' + k, 0, -0.3, 0);
    mk('hand' + k, 'fore' + k, 0, -0.28, 0);
  }
  b.hips.updateMatrixWorld(true);
  const names = Object.keys(b),
    pos = [],
    idx = [],
    si = [],
    sw = [];
  const part = (n, w, y0, y1, d) => {
    const m = b[n].matrixWorld,
      g = new T.BoxGeometry(w, Math.abs(y1 - y0), d);
    g.translate(0, (y0 + y1) / 2, 0);
    g.applyMatrix4(m);
    const o = pos.length / 3;
    pos.push(...g.attributes.position.array);
    for (const i of g.index.array) idx.push(i + o);
    for (let i = 0; i < g.attributes.position.count; i++) {
      si.push(names.indexOf(n), 0, 0, 0);
      sw.push(1, 0, 0, 0);
    }
  };
  part('hips', 0.34, -0.08, 0.14, 0.2);
  part('spine', 0.36, 0, 0.5, 0.2);
  part('head', 0.2, 0, 0.26, 0.22);
  for (const k of 'LR') {
    part('thigh' + k, 0.14, 0, -0.46, 0.14);
    part('shin' + k, 0.11, 0, -0.46, 0.11);
    part('foot' + k, 0.1, -0.08, 0, 0.24);
    part('arm' + k, 0.09, 0, -0.3, 0.09);
    part('fore' + k, 0.08, 0, -0.28, 0.08);
    part('hand' + k, 0.08, 0, -0.1, 0.05);
  }
  const g = new T.BufferGeometry();
  g.setAttribute('position', new T.Float32BufferAttribute(pos, 3));
  g.setAttribute('skinIndex', new T.Uint16BufferAttribute(si, 4));
  g.setAttribute('skinWeight', new T.Float32BufferAttribute(sw, 4));
  g.setIndex(idx);
  g.computeVertexNormals();
  const m = new T.SkinnedMesh(g, std('#c26a4a'));
  m.name = 'person';
  m.add(b.hips);
  m.bind(new T.Skeleton(names.map((n) => b[n])));
  s.add(m);
  m.frustumCulled = false;
  const leg = (k, fy, fz) => {
    const h = b.hips.position,
      dy = h.y - fy,
      dz = fz - h.z,
      L = 0.46,
      d = Math.min(Math.hypot(dy, dz), 2 * L - 1e-4),
      a = Math.acos(d / (2 * L)),
      th = Math.atan2(dz, dy);
    b['thigh' + k].rotation.x = -(th + a);
    b['shin' + k].rotation.x = 2 * a;
    b['foot' + k].rotation.x = -(b['thigh' + k].rotation.x + b['shin' + k].rotation.x);
  };
  return { b, m, leg };
}
const FOOT = 0.08;
// walk 0-2 s (four steps), jump 2.2-2.8, sit 3.2-3.8, pick 4.2
function stride(P, t) {
  const S = 0.5,
    step = 0.5;
  const foot = (k) => {
    const off = k === 'L' ? 0 : 1;
    let z = k === 'L' ? 0 : 0;
    const pts =
      k === 'L'
        ? [
            [0, 0],
            [0.5, 0],
            [1, 1],
            [1.5, 1],
            [2, 2],
          ]
        : [
            [0, 0],
            [0, 0],
            [0.5, 0.5],
            [1, 0.5],
            [1.5, 1.5],
            [2, 2],
          ];
    for (let i = 0; i < pts.length - 1; i++) {
      const [a, x] = pts[i],
        [b, y] = pts[i + 1];
      if (t >= a && t < b) {
        const u = sm((t - a) / (b - a));
        return [FOOT + (x !== y ? 0.12 * Math.sin((Math.PI * (t - a)) / (b - a)) : 0), (x + (y - x) * u) * S];
      }
    }
    return [FOOT, 2 * S];
  };
  let l = foot('L'),
    r = foot('R');
  let hz = (Math.min(t, 2) / 2) * 2 * S,
    hy = 0.95;
  if (t >= 2.2 && t < 2.8) {
    const u = (t - 2.2) / 0.6;
    const j = 1.0 * u * (1 - u);
    hy += j;
    l = [FOOT + j, l[1]];
    r = [FOOT + j, r[1]];
  }
  if (t >= 3.2) {
    const u = sm((t - 3.2) / 0.6);
    hy = 0.95 - 0.4 * u;
    hz = 2 * S - 0.36 * u;
  }
  P.b.hips.position.set(0, hy, hz);
  P.leg('L', ...l);
  P.leg('R', ...r);
  P.b.armR.rotation.x = t < 4 ? 0.3 * Math.sin(t * 6) : -1.1 * sm((t - 4) / 0.2);
}

/** No check may say FAIL. */
export const good = {
  glass: {
    dur: 2,
    intent: {
      subjects: [
        { of: 'node:vase', frame: 'whole' },
        { of: 'node:stem', frame: 'whole', min_visible: 0.3 },
      ],
    },
    make(R) {
      const { s, cam } = base({ light: false });
      s.environment = envmap(R);
      s.add(plane('table', 4, 4, '#a98', 0, 0, 0));
      const v = new T.Mesh(
        new T.CylinderGeometry(0.35, 0.3, 1, 32),
        new T.MeshPhysicalMaterial({ color: '#fff', transmission: 1, thickness: 0.1, roughness: 0, ior: 1.5 }),
      );
      v.name = 'vase';
      v.position.set(0, 0.501, 0);
      s.add(v);
      s.add(box('stem', 0.04, 1.3, 0.04, '#3a5', 0, 0.7, 0));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(3 * Math.sin(t * 0.5), 1.3, 3 * Math.cos(t * 0.5));
          cam.lookAt(0, 0.6, 0);
        },
      };
    },
  },
  mirror: {
    dur: 2,
    hdr: { depth_bits: 24 },
    intent: { subjects: [{ of: 'node:ball', frame: 'whole', min_visible: 0.9 }] },
    make() {
      const { s, cam } = base();
      s.add(plane('floor', 10, 10, '#876', 0, 0, 0));
      s.add(box('wall', 6, 3, 0.2, '#ccb', 0, 1.5, -2));
      const m = new A.Reflector(new T.PlaneGeometry(2, 2), { textureWidth: 512, textureHeight: 512 });
      m.position.set(0, 1.4, -1.895);
      m.name = 'mirror';
      s.add(m);
      s.add(ball('ball', 0.4, '#c33', 0.3, 0.4, 0));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(-1 + t, 1.5, 4);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  forest_fog: {
    dur: 3,
    hdr: { depth_bits: 24 },
    solids: (o) => o.name.startsWith('tree'),
    make() {
      const { s, cam } = base({ bg: '#aab' });
      s.fog = new T.FogExp2('#aab', 0.12);
      s.add(plane('ground', 60, 60, '#454', 0, 0, 0));
      for (let i = 0; i < 24; i++) {
        const x = (i % 2 ? 1 : -1) * (1.2 + ((i * 37) % 10) / 4);
        s.add(box('tree' + i, 0.4, 5, 0.4, '#432', x, 2.5, -i * 1.1));
      }
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0.2 * Math.sin(t * 2), 1.6 + 0.02 * Math.sin(t * 9), 4 - 7 * t);
          cam.lookAt(0, 1.6, -60);
        },
      };
    },
  },
  night_street: {
    dur: 4,
    make() {
      const { s, cam } = base({ bg: '#050812', light: false });
      s.add(plane('road', 12, 40, '#222', 0, 0, 0));
      for (let i = 0; i < 5; i++) {
        s.add(box('house' + i, 3, 4, 3, '#334', -5, 2, -i * 5));
        const w = new T.Mesh(new T.PlaneGeometry(0.6, 0.6), new T.MeshBasicMaterial({ color: '#ffcf70' }));
        w.position.set(-3.49, 2.2, -i * 5);
        w.rotation.y = Math.PI / 2;
        w.name = 'win' + i;
        s.add(w);
      }
      const l = new T.PointLight('#ffb050', 0, 30);
      l.position.set(0, 5, 0);
      l.name = 'lamp';
      s.add(l);
      const moon = new T.DirectionalLight('#89f', 0.05);
      s.add(moon);
      return {
        s,
        cam,
        seek(t) {
          l.intensity = t > 1.5 ? 80 : 0;
          cam.position.set(3, 1.7, 9 - t);
          cam.lookAt(-2, 1.6, -6);
        },
      };
    },
  },
  dawn: {
    dur: 4,
    make() {
      const { s, cam } = base({ light: false, bg: '#111' });
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0), box('barn', 3, 2, 2, '#a33', 0, 1, 0));
      const sun = new T.DirectionalLight('#fc8', 0);
      sun.position.set(5, 3, 2);
      s.add(sun);
      return {
        s,
        cam,
        seek(t) {
          sun.intensity = 4 * sm((t - 0.3) / 3);
          cam.position.set(4, 2, 7);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  dolly_zoom: {
    dur: 3,
    intent: { subjects: [{ of: 'node:hero', frame: 'whole', min_height: 0.3, min_visible: 0.9 }] },
    make() {
      const { s, cam } = base();
      s.add(plane('ground', 80, 80, '#686', 0, 0, 0), box('hero', 0.6, 1.8, 0.4, '#36c', 0, 0.9, 0));
      for (let i = 0; i < 8; i++) s.add(box('col' + i, 0.5, 6, 0.5, '#ba8', i % 2 ? 3 : -3, 3, -4 - i * 2));
      return {
        s,
        cam,
        seek(t) {
          const d = 4 + 10 * sm(t / 3);
          cam.position.set(0, 1.2, d);
          cam.fov = (2 * Math.atan(1.4 / d) * 180) / Math.PI;
          cam.updateProjectionMatrix();
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  orbit_product: {
    dur: 4,
    hdr: { depth_bits: 24 },
    solids: ['pedestal', 'shoe'],
    intent: { subjects: [{ of: 'node:shoe', frame: 'whole', min_visible: 0.6 }], contacts: [{ a: 'node:shoe', on: 'node:pedestal', from: 0, to: 4 }] },
    make(R) {
      const { s, cam } = base();
      s.add(
        plane('floor', 20, 20, '#eee', 0, 0, 0),
        plane('rug', 3, 3, '#b55', 0, 0.005, 0),
        box('pedestal', 1, 1, 1, '#fff', 0, 0.5, 0),
        box('shoe', 0.6, 0.3, 0.3, '#e63', 0, 1.15, 0),
      );
      return {
        s,
        cam,
        seek(t) {
          const a = (t / 4) * Math.PI * 2;
          cam.position.set(3.2 * Math.sin(a), 2, 3.2 * Math.cos(a));
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  handheld_room: {
    dur: 3,
    hdr: { depth_bits: 24 },
    make() {
      const { s, cam } = base({ near: 0.05 });
      const r = new T.Mesh(new T.BoxGeometry(6, 3, 8), std('#dcb', { side: T.BackSide }));
      r.position.set(0, 1.5, 0);
      r.name = 'room';
      s.add(r, box('desk', 1.6, 0.75, 0.8, '#853', 0, 0.375, -2), box('lamp', 0.15, 0.5, 0.15, '#dd8', 0.5, 1, -2));
      const pic = new T.Mesh(new T.PlaneGeometry(1.2, 0.8), new T.MeshStandardMaterial({ map: ctex('HOME') }));
      pic.position.set(-1, 1.7, -3.99);
      pic.name = 'picture';
      s.add(pic);
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0.03 * Math.sin(t * 3.1) + 0.01 * Math.sin(t * 17), 1.6 + 0.02 * Math.sin(t * 4.3), 3 - 0.4 * t);
          cam.rotation.set(-0.12 + 0.01 * Math.sin(t * 5.3), 0.012 * Math.sin(t * 2.9), 0.008 * Math.sin(t * 3.7));
        },
      };
    },
  },
  walker: {
    dur: 5,
    hdr: { depth_bits: 24 },
    solids: ['chair'],
    intent: { subjects: [{ of: 'node:person', frame: 'whole', min_visible: 0.5 }] },
    contacts: (R) => [
      { a: 'joint:' + R + '/footL', on: 'node:floor', from: 0, to: 0.45, offset: 0.08 },
      { a: 'joint:' + R + '/footL', on: 'node:floor', from: 1.05, to: 1.45, offset: 0.08 },
      { a: 'joint:' + R + '/footR', on: 'node:floor', from: 0.55, to: 0.95, offset: 0.08 },
      { a: 'joint:' + R + '/footL', on: 'node:floor', from: 2.85, to: 4.9, offset: 0.08 },
      { a: 'joint:' + R + '/footR', on: 'node:floor', from: 2.85, to: 4.9, offset: 0.08 },
    ],
    make() {
      const { s, cam } = base();
      s.add(plane('floor', 12, 12, '#9a8', 0, 0, 0), box('chair', 0.5, 0.45, 0.45, '#652', 0, 0.225, 0.5));
      const P = person(s);
      const cup = box('cup', 0.08, 0.1, 0.08, '#fff', -0.24, 0.9, 1.35);
      const tab = box('table', 0.5, 0.04, 0.3, '#531', -0.24, 0.83, 1.5);
      s.add(cup, tab);
      cup.position.z = 1.42;
      let held = false;
      return {
        s,
        cam,
        seek(t) {
          stride(P, t);
          s.updateMatrixWorld(true);
          if (t >= 4.3 && !held) {
            P.b.handR.attach(cup);
            held = true;
          }
          if (held) P.b.armR.rotation.x = -1.1 - 0.5 * sm((t - 4.3) / 0.5);
          s.getObjectByName('chair').position.z = -4 + 4.5 * sm((t - 2) / 0.9);
          cam.position.set(4.6, 1.4, 0.6);
          cam.lookAt(0, 1, 0.6);
        },
      };
    },
  },
  cuts: {
    dur: 3,
    make() {
      const { s, cam } = base();
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0), box('hero', 0.6, 1.8, 0.4, '#36c', 0, 0.9, 0));
      const c2 = new T.PerspectiveCamera(25, D, 0.1, 100);
      c2.name = 'close';
      cam.name = 'wide';
      return {
        s,
        cam,
        seek(t, k, rec) {
          if (t < 1 || t >= 2) {
            if (rec) rec.setCamera(cam, 'wide');
            cam.position.set(4, 2, 6 + t * 0.2);
            cam.lookAt(0, 1, 0);
          } else {
            if (rec) rec.setCamera(c2, 'close');
            c2.position.set(-1, 1.6, 3 - 0.2 * t);
            c2.lookAt(0, 1.5, 0);
          }
        },
      };
    },
  },
  textures: {
    dur: 2,
    async make() {
      const { s, cam } = base();
      const c = document.createElement('canvas');
      c.width = c.height = 8;
      const u = c.toDataURL();
      const tex = await new T.TextureLoader().loadAsync(u);
      s.add(plane('ground', 10, 10, '#777', 0, 0, 0), box('crate', 1, 1, 1, new T.MeshStandardMaterial({ map: tex }), -1, 0.5, 0));
      const d = new T.DataTexture(new Uint8Array([255, 0, 0, 255]), 1, 1);
      d.needsUpdate = true;
      s.add(box('data', 1, 1, 1, new T.MeshStandardMaterial({ map: d }), 1, 0.5, 0));
      const rt = new T.WebGLRenderTarget(64, 64);
      s.add(box('screen', 1, 1, 0.1, new T.MeshBasicMaterial({ map: rt.texture }), 0, 2, 0));
      const bm = await createImageBitmap(c);
      const bt = new T.Texture(bm);
      bt.needsUpdate = true;
      s.add(box('bitmap', 0.5, 0.5, 0.5, new T.MeshStandardMaterial({ map: bt }), 0, 0.25, 1));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(2 * Math.sin(t), 2, 6);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  instanced: {
    dur: 2,
    hdr: { depth_bits: 24 },
    make() {
      const { s, cam } = base();
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0));
      const n = 60,
        im = new T.InstancedMesh(new T.BoxGeometry(0.3, 1, 0.3), std('#a5c'), n);
      im.name = 'crowd';
      s.add(im);
      const pts = new T.Points(
        new T.BufferGeometry().setAttribute(
          'position',
          new T.Float32BufferAttribute(
            Array.from({ length: 300 }, (_, i) => ((i * 7919) % 100) / 10 - 5),
            3,
          ),
        ),
        new T.PointsMaterial({ size: 0.05 }),
      );
      s.add(pts);
      const sp = new T.Sprite(new T.SpriteMaterial({ map: ctex('Hi') }));
      sp.position.set(0, 2.2, 0);
      s.add(sp);
      const m = new T.Matrix4();
      return {
        s,
        cam,
        seek(t) {
          for (let i = 0; i < n; i++) im.setMatrixAt(i, m.makeTranslation((i % 10) - 4.5, 0.5 + 0.3 * Math.abs(Math.sin(t * 5 + i)), -Math.floor(i / 10)));
          im.instanceMatrix.needsUpdate = true;
          im.computeBoundingSphere();
          im.computeBoundingBox();
          cam.position.set(0, 3, 8);
          cam.lookAt(0, 0.5, -2);
        },
      };
    },
  },
  lshape_house: {
    dur: 2,
    hdr: { depth_bits: 24 },
    make() {
      const { s, cam } = base();
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0), box('wingA', 4, 2, 1.5, '#d8c7a0', 0, 1, 0), box('wingB', 1.5, 2, 4, '#d8c7a0', 1.25, 1, 1.25));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(6 - t, 4, 8);
          cam.lookAt(0, 0.6, 1);
        },
      };
    },
  },
  road_decals: {
    dur: 2,
    hdr: { depth_bits: 24 },
    make() {
      const { s, cam } = base({ far: 500 });
      s.add(plane('ground', 200, 200, '#565', 0, 0, 0));
      s.add(plane('road', 6, 200, '#333', 0, 0.02, 0));
      for (let i = 0; i < 12; i++)
        s.add(
          plane(
            'dash' + i,
            0.2,
            2,
            new T.MeshStandardMaterial({ color: '#fff', polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -1 }),
            0,
            0.02,
            4 - i * 5,
          ),
        );
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0, 1.6, 8 - 6 * t);
          cam.lookAt(0, 0.5, -40);
        },
      };
    },
  },
  doorway: {
    dur: 3,
    solids: ['left', 'right', 'lintel'],
    make() {
      const { s, cam } = base();
      s.add(
        plane('ground', 40, 40, '#686', 0, 0, 0),
        box('left', 4, 3, 0.3, '#cba', -2.6, 1.5, 0),
        box('right', 4, 3, 0.3, '#cba', 2.6, 1.5, 0),
        box('lintel', 1.2, 0.8, 0.3, '#cba', 0, 2.6, 0),
        ball('lamp', 0.3, '#fd5', 0, 1.4, -5),
      );
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0.1 * Math.sin(t * 3), 1.6, 4 - 2.2 * t);
          cam.lookAt(0, 1.5, -6);
        },
      };
    },
  },
  iso_ortho: {
    dur: 2,
    hdr: { depth_bits: 24 },
    intent: { subjects: [{ of: 'node:tower', frame: 'whole', min_visible: 0.5 }] },
    make() {
      const { s } = base();
      const cam = new T.OrthographicCamera(-5 * D, 5 * D, 5, -5, 0.1, 60);
      s.add(plane('ground', 9, 9, '#686', 0, 0, 0), box('tower', 1, 3, 1, '#36c', 0, 1.5, 0), box('hut', 1.5, 1, 1.5, '#c63', 2, 0.5, 1.5));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(12 * Math.cos(0.8 + t * 0.2), 10, 12 * Math.sin(0.8 + t * 0.2));
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  elevator: {
    dur: 3,
    solids: ['lift', 'crate'],
    intent: { contacts: [{ a: 'node:crate', on: 'node:lift', from: 0, to: 3 }] },
    make() {
      const { s, cam } = base();
      const l = box('lift', 2, 0.2, 2, '#889', 0, 0.1, 0),
        c = box('crate', 0.6, 0.6, 0.6, '#c93', 0.2, 0.5, 0);
      s.add(plane('ground', 20, 20, '#686', 0, -0.1, 0), l, c);
      return {
        s,
        cam,
        seek(t) {
          const y = 2 * sm(t / 3),
            a = t * 0.5;
          l.position.y = 0.1 + y;
          l.rotation.y = a;
          c.position.set(0.2 * Math.cos(a), 0.5 + y, -0.2 * Math.sin(a));
          c.rotation.y = a;
          cam.position.set(4, 2.5, 6);
          cam.lookAt(0, 1.2, 0);
        },
      };
    },
  },
  car_follow: {
    dur: 2,
    fps: 30,
    hdr: { depth_bits: 24 },
    solids: ['body', 'rock'],
    intent: { subjects: [{ of: 'node:car', frame: 'whole' }], level: { max_roll_deg: 4 } },
    make() {
      const { s, cam } = base({ far: 300 });
      const car = new T.Group();
      car.name = 'car';
      const body = box('body', 1.6, 0.7, 3.4, '#c22', 0, 0.7, 0);
      car.add(body, box('cabin', 1.4, 0.5, 1.6, new T.MeshPhysicalMaterial({ color: '#113', transparent: true, opacity: 0.6 }), 0, 1.3, 0.1));
      const w = [];
      for (const [x, z] of [
        [0.8, 1.1],
        [-0.8, 1.1],
        [0.8, -1.1],
        [-0.8, -1.1],
      ]) {
        const m = new T.Mesh(new T.CylinderGeometry(0.35, 0.35, 0.2, 24), std('#111'));
        m.rotation.z = Math.PI / 2;
        m.position.set(x, 0.35, z);
        car.add(m);
        w.push(m);
      }
      s.add(plane('ground', 20, 300, '#665', 0, 0, -60), car, box('rock', 1, 1, 1, '#777', 4, 0.5, -10));
      car.add(cam);
      cam.position.set(0, 2.4, 7);
      cam.lookAt(0, 1, 0);
      return {
        s,
        cam,
        seek(t) {
          car.position.z = -10 * t;
          w.forEach((m) => (m.rotation.x = (-10 * t) / 0.35));
          cam.rotation.z = 0.03 * Math.sin(t * 2);
        },
      };
    },
  },
  shadow_catcher: {
    dur: 1,
    hdr: { depth_bits: 24 },
    make() {
      const { s, cam } = base();
      s.add(plane('ground', 10, 10, '#ddd', 0, 0, 0));
      const sh = new T.Mesh(new T.PlaneGeometry(10, 10), new T.ShadowMaterial({ opacity: 0.4 }));
      sh.rotation.x = -Math.PI / 2;
      sh.name = 'catcher';
      sh.position.y = 0.001;
      s.add(sh, ball('b', 0.5, '#36c', 0, 0.5, 0));
      const blob = new T.Mesh(new T.CircleGeometry(0.6, 24), new T.MeshBasicMaterial({ color: '#000', transparent: true, opacity: 0.3, depthWrite: false }));
      blob.rotation.x = -Math.PI / 2;
      blob.position.y = 0.002;
      blob.name = 'blob';
      s.add(blob);
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(2 + t, 2, 5);
          cam.lookAt(0, 0.4, 0);
        },
      };
    },
  },
  underwater: {
    dur: 2,
    make() {
      const { s, cam } = base({ bg: '#046' });
      s.fog = new T.Fog('#046', 2, 18);
      const surf = new T.Mesh(
        new T.PlaneGeometry(30, 30, 20, 20),
        new T.MeshStandardMaterial({ color: '#4ad', transparent: true, opacity: 0.5, side: T.DoubleSide }),
      );
      surf.rotation.x = Math.PI / 2;
      surf.position.y = 3;
      surf.name = 'surface';
      const p0 = surf.geometry.attributes.position.array.slice();
      s.add(surf, plane('sand', 30, 30, '#cb8', 0, -1, 0));
      const f = new T.Group();
      f.name = 'fish';
      f.add(ball('fb', 0.3, '#f80', 0, 0, 0));
      const tail = box('tail', 0.02, 0.3, 0.3, '#fa3', 0, 0, 0.4);
      f.add(tail);
      f.children[0].scale.set(0.5, 0.8, 1.4);
      s.add(f);
      return {
        s,
        cam,
        seek(t) {
          const a = surf.geometry.attributes.position;
          for (let i = 0; i < a.count; i++) a.setZ(i, 0.15 * Math.sin(p0[i * 3] + t * 2));
          a.needsUpdate = true;
          f.position.set(-2 + 2 * t, 0.5 + 0.2 * Math.sin(t * 3), 0);
          tail.rotation.y = 0.4 * Math.sin(t * 14);
          cam.position.set(0, 0.6, 6);
          cam.lookAt(0, 0.6, 0);
        },
      };
    },
  },
  mat_env: {
    dur: 2,
    make(R) {
      const { s, cam } = base({ light: false });
      const e = envmap(R);
      s.add(
        plane('floor', 10, 10, new T.MeshStandardMaterial({ color: '#aaa', envMap: e }), 0, 0, 0),
        ball('chrome', 0.6, new T.MeshStandardMaterial({ color: '#fff', metalness: 1, roughness: 0.1, envMap: e }), 0, 0.6, 0),
      );
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(2 + t, 1.5, 4);
          cam.lookAt(0, 0.5, 0);
        },
      };
    },
  },
  lightmap: {
    dur: 2,
    make() {
      const { s, cam } = base({ light: false });
      const d = new T.DataTexture(new Uint8Array([200, 200, 180, 255]), 1, 1);
      d.needsUpdate = true;
      s.add(plane('floor', 10, 10, new T.MeshStandardMaterial({ color: '#aaa', lightMap: d }), 0, 0, 0));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(2 + t, 1.5, 4);
          cam.lookAt(0, 0.5, 0);
        },
      };
    },
  },
  lamp_on_late: {
    dur: 4,
    make() {
      const { s, cam } = base({ light: false, bg: '#000' });
      const l = new T.PointLight('#fc8', 0);
      l.position.set(1, 2, 2);
      s.add(l, plane('floor', 10, 10, '#aaa', 0, 0, 0), box('desk', 1, 0.7, 0.6, '#853', 0, 0.35, 0));
      return {
        s,
        cam,
        seek(t) {
          l.intensity = 30 * sm((t - 1.5) / 0.4);
          cam.position.set(1, 1.5, 4);
          cam.lookAt(0, 0.4, 0);
        },
      };
    },
  },
  hud: {
    dur: 2,
    hdr: { depth_bits: 24 },
    intent: { subjects: [{ of: 'node:label', min_visible: 0.9 }] },
    make() {
      const { s, cam } = base();
      s.add(plane('ground', 20, 20, '#686', 0, 0, 0), box('wall', 4, 3, 0.2, '#caa', 0, 1.5, 1));
      const m = new T.Mesh(new T.PlaneGeometry(1, 0.4), new T.MeshBasicMaterial({ map: ctex('YOU'), depthTest: false }));
      m.renderOrder = 9;
      m.name = 'label';
      m.position.set(0, 1.4, 0);
      s.add(m);
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0.3 * t, 1.5, 6);
          cam.lookAt(0, 1.4, 0);
        },
      };
    },
  },
  leaves: {
    dur: 2,
    hdr: { depth_bits: 24 },
    intent: { subjects: [{ of: 'node:bird', min_visible: 0.3 }] },
    make() {
      const { s, cam } = base();
      const c = document.createElement('canvas');
      c.width = c.height = 64;
      const x = c.getContext('2d');
      x.fillStyle = '#3a5';
      for (let i = 0; i < 8; i++) x.fillRect((i * 23) % 60, (i * 17) % 60, 6, 6);
      const t0 = new T.CanvasTexture(c);
      const m = new T.Mesh(new T.PlaneGeometry(3, 3), new T.MeshStandardMaterial({ map: t0, alphaTest: 0.5, side: T.DoubleSide }));
      m.name = 'leaves';
      m.position.set(0, 1.2, 1);
      s.add(plane('ground', 20, 20, '#686', 0, 0, 0), ball('bird', 0.4, '#c33', 0, 1.2, 0), m);
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0.3 * t, 1.5, 6);
          cam.lookAt(0, 1.2, 0);
        },
      };
    },
  },
  cutaway: {
    dur: 2,
    hdr: { depth_bits: 24 },
    intent: { subjects: [{ of: 'node:engine', min_visible: 0.6 }] },
    make(R) {
      const { s, cam } = base();
      R.localClippingEnabled = true;
      const h = box(
        'hull',
        3,
        1.4,
        1.4,
        new T.MeshStandardMaterial({ color: '#88a', side: T.DoubleSide, clippingPlanes: [new T.Plane(new T.Vector3(0, 0, -1), 0)] }),
        0,
        1,
        0,
      );
      s.add(plane('ground', 20, 20, '#686', 0, 0, 0), h, box('engine', 1, 0.6, 0.6, '#c60', 0, 1, 0));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0.5 * t, 1.5, 6);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  decal_nodepth: {
    dur: 2,
    hdr: { depth_bits: 24 },
    make() {
      const { s, cam } = base();
      const d = plane('stain', 1, 1, new T.MeshStandardMaterial({ color: '#400', depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2 }), 0, 0, 0);
      s.add(plane('ground', 20, 20, '#686', 0, 0, 0), d);
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0.5 * t, 1.5, 4);
          cam.lookAt(0, 0, 0);
        },
      };
    },
  },
};

/** The planted fault must be named, in its time. */
export const bad = {
  b_wall: {
    dur: 3,
    solids: ['wall'],
    make() {
      const { s, cam } = base();
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0), box('wall', 6, 3, 0.3, '#cba', 0, 1.5, 0));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(0, 1.6, 4 - 2.8 * t);
          cam.lookAt(0, 1.6, -20);
        },
      };
    },
  },
  b_slide: {
    dur: 3,
    intent: { contacts: [{ a: 'node:boot', on: 'node:floor', from: 0, to: 3 }] },
    make() {
      const { s, cam } = base();
      const b = box('boot', 0.2, 0.2, 0.4, '#321', 0, 0.1, 0);
      s.add(plane('floor', 10, 10, '#aa9', 0, 0, 0), b);
      return {
        s,
        cam,
        seek(t) {
          b.position.x = t > 1.5 ? (t - 1.5) * 0.3 : 0;
          cam.position.set(1, 1, 3);
          cam.lookAt(0, 0.2, 0);
        },
      };
    },
  },
  b_sink: {
    dur: 3,
    intent: { contacts: [{ a: 'node:boot', on: 'node:floor', from: 0, to: 3 }] },
    make() {
      const { s, cam } = base();
      const b = box('boot', 0.2, 0.2, 0.4, '#321', 0, 0.1, 0);
      s.add(plane('floor', 10, 10, '#aa9', 0, 0, 0), b);
      return {
        s,
        cam,
        seek(t) {
          b.position.y = t >= 1 && t < 2 ? 0.04 : 0.1;
          cam.position.set(1, 1, 3);
          cam.lookAt(0, 0.2, 0);
        },
      };
    },
  },
  b_tex: {
    dur: 1,
    async make() {
      const { s, cam } = base();
      const t0 = new T.TextureLoader().load(
        '/none.png',
        () => {},
        undefined,
        () => {},
      );
      await new Promise((r) => setTimeout(r, 300));
      s.add(plane('floor', 10, 10, '#aa9', 0, 0, 0), box('crate', 1, 1, 1, new T.MeshStandardMaterial({ map: t0 }), 0, 0.5, 0));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(1 + t, 1, 3);
          cam.lookAt(0, 0.2, 0);
        },
      };
    },
  },
  b_light: {
    dur: 4,
    make() {
      const { s, cam } = base({ light: false });
      const l = new T.DirectionalLight('#fff', 3);
      s.add(l, plane('floor', 10, 10, '#aa9', 0, 0, 0), box('crate', 1, 1, 1, '#c93', 0, 0.5, 0));
      return {
        s,
        cam,
        seek(t) {
          l.visible = t < 1;
          cam.position.set(1 + t * 0.2, 1, 3);
          cam.lookAt(0, 0.2, 0);
        },
      };
    },
  },
  b_fight: {
    dur: 2,
    hdr: { depth_bits: 24 },
    make() {
      const { s, cam } = base();
      s.add(plane('floor', 10, 10, '#aa9', 0, 0, 0), plane('rug', 2, 2, '#b22', 0, 0, 0));
      return {
        s,
        cam,
        seek(t) {
          cam.position.set(1 + t, 2, 4);
          cam.lookAt(0, 0.2, 0);
        },
      };
    },
  },
  b_frame: {
    dur: 3,
    intent: { subjects: [{ of: 'node:hero', frame: 'whole' }] },
    make() {
      const { s, cam } = base();
      const h = box('hero', 0.6, 1.8, 0.4, '#36c', 0, 0.9, 0);
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0), h);
      return {
        s,
        cam,
        seek(t) {
          h.position.x = 1.5 * t;
          cam.position.set(0, 1.2, 6);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  b_hidden: {
    dur: 3,
    intent: { subjects: [{ of: 'node:hero', min_visible: 0.5 }] },
    make() {
      const { s, cam } = base();
      const p = box('post', 1.2, 3, 0.3, '#888', -3, 1.5, 2);
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0), box('hero', 0.6, 1.8, 0.4, '#36c', 0, 0.9, 0), p);
      return {
        s,
        cam,
        seek(t) {
          p.position.x = -3 + 2 * t;
          cam.position.set(0, 1.2, 6);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  b_solids: {
    dur: 3,
    solids: ['a', 'b'],
    make() {
      const { s, cam } = base();
      const a = box('a', 1, 1, 1, '#c33', -2, 0.5, 0),
        b = box('b', 1, 1, 1, '#3c3', 0, 0.5, 0);
      b.rotation.y = 0.4;
      s.add(plane('ground', 40, 40, '#686', 0, 0, 0), a, b);
      return {
        s,
        cam,
        seek(t) {
          a.position.x = -2 + 0.6 * t;
          cam.position.set(0, 2, 6);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
  b_knee: {
    dur: 3,
    limits: { shinL: { axis: [1, 0, 0], twist_deg: [0, 150], swing_deg: 5 } },
    make() {
      const { s, cam } = base();
      const P = person(s);
      s.add(plane('floor', 12, 12, '#9a8', 0, 0, 0));
      return {
        s,
        cam,
        seek(t) {
          stride(P, Math.min(t, 0.9) * 0);
          P.b.shinL.rotation.x = 0.5 - 0.4 * t;
          cam.position.set(4, 1.4, 1);
          cam.lookAt(0, 1, 0);
        },
      };
    },
  },
};
