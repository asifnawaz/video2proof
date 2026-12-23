// A camera that flies through a solid box, recorded from three.js.
//   VIDEO2PROOF_THREE=/path/to/three.module.js node examples/three/orbit.mjs out.jsonl
//   (or install three next to this file and leave VIDEO2PROOF_THREE unset)
//   video2proof check out.jsonl        finds cam.solid at the second the camera is inside the box
import { ThreeRecorder } from '../../recorders/js/three.mjs';

const THREE = await import(process.env.VIDEO2PROOF_THREE || 'three');
const out = process.argv[2] || 'orbit.jsonl';

const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(50, 16 / 9, 0.1, 100);
const wall = new THREE.Mesh(new THREE.BoxGeometry(2, 2, 2), new THREE.MeshStandardMaterial({ color: 0xc8785a }));
wall.name = 'wall';
scene.add(wall, new THREE.DirectionalLight(0xffffff, 3));

const rec = new ThreeRecorder({ scene, camera, size: [1280, 720], fps: 10, duration: 2, solids: ['wall'] });
await rec.record((t) => { camera.position.set(0, 0.2, 6 - 6 * t); camera.lookAt(0, 0.2, -10); camera.updateMatrixWorld(); });
const film = rec.film();
await film.save(out);
console.log('wrote', out, film.samples.length, 'frames');
