// Writes a film of one frame with many texts over each other, to time a check: node many_texts.mjs [N] > many.jsonl
const n = +process.argv[2] || 2000, [w, h] = [1080, 1920];
let seed = 7;
const rand = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
const px = (v) => Math.round(v * 100) / 100;
const ops = Array.from({ length: n }, (_, i) => {
  const [bw, bh] = [260 + rand() * 390, 52 + rand() * 65];
  const paint = [0, 0, 0].map(() => Math.floor(rand() * 255));
  return { kind: 'text', id: 't' + i, box: [px(rand() * (w - bw)), px(rand() * (h - bh)), px(bw), px(bh)], paint: [...paint, 1], text: { string: 'line ' + i, px: px(bh) } };
});
console.log(JSON.stringify({ type: 'header', format: 1, size: [w, h], fps: 30, duration: 1 / 30, sampling: 'frames', background: [12, 18, 40, 1] }));
console.log(JSON.stringify({ type: 'sample', t: 0, ops }));
console.log(JSON.stringify({ type: 'end', samples: 1 }));
