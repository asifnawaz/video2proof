// A title card with a car that drives across it, recorded from a canvas 2D context.
//   node examples/canvas2d/poster.mjs out.jsonl     then:   video2proof check out.jsonl --profile vertical
// No browser needed: the recorder works without a real context (text boxes are then estimates and marked inexact).
// In a page, pass canvas.getContext('2d') as ctx and the boxes of text come from the browser's own measurement.
import { Canvas2DRecorder } from '../../recorders/js/canvas2d.mjs';

const out = process.argv[2] || 'poster.jsonl';
const rec = new Canvas2DRecorder({ size: [1080, 1920], fps: 10, duration: 3, header: { safe: { text: [64, 268, 952, 980] } } });
rec.fontLoaded = (family) => family !== 'Poster'; // pretend the poster font did not load: video2proof will say so

await rec.record((ctx, t) => {
  ctx.fillStyle = '#14203c'; rec.tag('sky'); ctx.fillRect(0, 0, 1080, 1500);
  ctx.fillStyle = '#3c3c46'; rec.tag('road'); ctx.fillRect(0, 1500, 1080, 420);
  ctx.fillStyle = '#288c50'; rec.tag('tree'); ctx.fillRect(900, 1000, 120, 500);
  ctx.fillStyle = '#e6503c'; rec.tag('car'); ctx.fillRect(100 + 270 * t, 1300, 300, 200); // reaches the tree at the end
  ctx.fillStyle = '#ffffff'; ctx.font = '96px Poster, sans-serif'; rec.tag('title'); ctx.fillText('Leaves at nine', 90, 380);
  ctx.font = '64px Inter, sans-serif'; rec.tag('late'); ctx.fillText('Tickets on board', 90, 1700); // under the bottom safe line
});
const film = rec.film();
film.intent({ subjects: [{ of: 'op:car', frame: 'whole' }], apart: [{ a: 'op:car', b: 'op:tree' }] });
await film.save(out);
console.log('wrote', out, film.samples.length, 'frames');
