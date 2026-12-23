// The repair step of an agent, written out as a table: for each check that fails, what to change in the video. A real agent
// changes its own drawing code and renders again; here the film itself is changed, so that the loop can be run anywhere.
// usage: video2proof check film.jsonl --format json | node fix.mjs film.jsonl fixed.jsonl
import { readFileSync, writeFileSync } from 'node:fs';
const [, , from, to] = process.argv;
const failed = JSON.parse(readFileSync(0, 'utf8')).checks.filter((c) => c.verdict === 'FAIL').map((c) => c.id);
const lines = readFileSync(from, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
const ops = (id, change) => { for (const l of lines) for (const op of l.ops || []) if (op.id === id) change(op, l.t); };
const repairs = {
  'text.safe': () => ops('low', (o) => { o.box[1] = 1010; }), // move it up into the safe zone
  'text.overlap': () => ops('platform', (o) => { o.box[1] = 420; }), // one line further down
  'text.contrast': () => ops('faint', (o) => { o.paint = [255, 255, 255, 1]; }),
  'text.font': () => { for (const f of lines[0].fonts) f.loaded = true; }, // wait for the font before the first frame
  'box.frame': () => ops('bus', (o, t) => { o.box[0] = 100 + 110 * t; }), // slower, so it stays in the picture ...
  'box.apart': () => ops('bus', (o, t) => { o.box[0] = 100 + 110 * t; }), // ... and stops before the tree
  'box.size': () => ops('bird', (o) => { o.box[2] = 200; o.box[3] = 100; }),
  'box.hidden': () => ops('sign', (o) => { o.box[0] = 700; }), // out from behind the tree
  'box.opaque': () => ops('card', (o) => { o.alpha = 1; }),
  'box.inside': () => ops('card', (o) => { o.box[2] = 640; }), // a card as wide as its label
  'box.contact': () => ops('crate', (o) => { o.box[1] = 1380; }), // down onto the road
};
for (const id of failed) (repairs[id] || (() => console.log('no repair is known for ' + id)))();
writeFileSync(to, lines.map((l) => JSON.stringify(l)).join('\n') + '\n');
console.log('changed the film for: ' + failed.join(', '));
