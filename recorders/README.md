# Recorders

A recorder turns what your program draws into a film (see `docs/FORMAT.md`). They sit beside the checks: the checks never run your code.

| recorder | file | use |
|---|---|---|
| film writers | `js/film.mjs`, `python/film.py` | write a film by hand, from any language |
| canvas 2D | `js/canvas2d.mjs` | wraps a 2D context; every draw call is written down |
| three.js | `js/three.mjs` | reads a scene and a camera; needs no three.js import |
| Blender | `blender/record.py` | writes a film from an open scene |
| glTF, GLB, video | `video2proof record FILE -o OUT.jsonl` | built into the program; `video2proof check FILE` records in memory |

All of them write `sampling: "frames"`: one sample for every video frame, at t = k / fps. Plain JavaScript, no packages. Tests (`-B` keeps compiled Python files, which hold the paths of your machine, out of the tree): `node --test recorders/js/test/*.test.mjs`, `python3 -B recorders/python/test_film.py`, `python3 -B recorders/blender/test/test_record.py`.

`js/test/browser.test.mjs` runs the canvas and three.js recorders in a real browser and compares their boxes with the pixels of the page. It looks for Chromium, Chrome or Edge on the PATH (or set `VIDEO2PROOF_BROWSER` to the program), starts it without a window, with a fresh profile in the temp folder and no address but this machine, and is skipped with a message when there is none. Its three.js half needs `VIDEO2PROOF_THREE`, and `ffmpeg` for the video texture.

`js/test/regression.test.mjs` records the films in `regression/` again and compares them with the kept ones; the 3D half needs the browser and `VIDEO2PROOF_THREE` with its `examples` folder beside it.

Set `VIDEO2PROOF_BIN` to a built video2proof binary and every test also passes its film through the real reader. Set `VIDEO2PROOF_THREE` to a three.module.js and the three.js test also runs against the real library (tested with three.js 0.170.0 and 0.180.0; an earlier version of the recorder with 0.184.0).

## Canvas 2D

```js
import { Canvas2DRecorder } from './recorders/js/canvas2d.mjs';
const rec = new Canvas2DRecorder({ size: [1080, 1920], fps: 30, duration: 4, ctx: canvas.getContext('2d') });
await rec.record((ctx, t) => {            // draw the frame at t from t alone
  rec.tag('title');                       // name what is drawn next; the intent refers to it as op:title
  ctx.fillText('Leaves at nine', 90, 300);
});
await rec.film().save('film.jsonl');      // Node; in a page rec.film().toJSONL() gives the text, see examples/canvas2d/page.html
```

- Every call goes on to the real context, if you give one. Without one nothing is drawn and text boxes are estimates, marked `inexact`, so a check answers UNSURE instead of guessing.
- Written: transform, global alpha, fill and stroke colour (CSS colours, linear gradients, radial and conic gradients as a colour range), rectangle and path clips, arcs and curves flattened to 0.25 px, text boxes from `measureText`, images by their box.
- `Path2D` is recorded like any other path, also from SVG path data and with `addPath`. The recorder has to see how it is made, so import it before any code that makes one. An earlier one, and any call of the context that this recorder does not know, is written as something unknown that may lie anywhere in the clip, and counted in the header notes. A check then says UNSURE where it matters. A number that is not finite stops the film, with the name of the call, its second and the tag being drawn; one that spoils no operation, such as a colour with NaN in it, is a note.
- `putImageData` is written with the colour, or the range of colours, of its pixels.
- A clip by a path gives its outline to a rectangle or an image that fills it. Marked `inexact`, never guessed: other things that such a clip cuts, filters, shadows, dashes, a partial `clearRect`. Blend modes are named, and the checks do not calculate them. Unknown colours (patterns, images, colour spaces this recorder cannot read) have no paint.
- Fonts: `document.fonts.check` says true for a family that does not exist, so the recorder measures instead. It sets some text in the family with each of three plain fonts behind it. When all three are as wide as the plain fonts alone, the family is not there. It is measured when first used and again at the end. Without a way to measure, `loaded` is left out and `text.font` says UNSURE. Give `fontLoaded(family)` to decide it yourself.
- **Tested in one real browser**, Microsoft Edge 159: 300 random paths against `isPointInPath`, and 14 shapes and texts (turned, scaled, clipped, aligned, letter-spaced, squeezed by `maxWidth`, curves, mitres, images) in five frames each. No pixel lay more than 1.5 px outside of its box. Boxes round plain shapes and level text were as tight as that; a box round turned text, a curve or a mitred line may stand out by up to 9 px, the limit of the test. Other browsers were not tried.

## three.js

```js
import { ThreeRecorder } from './recorders/js/three.mjs';
const rec = new ThreeRecorder({ scene, camera, size: [1920, 1080], fps: 30, duration: 4, solids: ['wall'] });
await rec.record((t) => { mixer.setTime(t); });   // or rec.capture(t) after you posed the scene yourself
await rec.film().save('film.jsonl');
```

Records the camera (a camera with scale is refused: a film view is a rotation and a translation), meshes as nodes with bounds and, up to `vertexBudget` vertices (4000), their triangles; skinned, morphed and instanced meshes by the bounds of each pose; materials and whether each texture loaded (a playing video by its `videoWidth`); lights, without those in hidden groups; skeletons as rigs (give joint limits with `limits: { boneName: { axis, twist_deg, swing_deg } }`). Of a material it writes what the checks must know: depth test and depth write, holes (alpha test with a map, alpha hash, clipping planes, stencil, wireframe), light of its own (a light map, or an environment map set on the material), and `inexact` for a shader of its own (`ShaderMaterial`, node materials, `onBeforeCompile`). A mesh with a displacement map is recorded by widened bounds. Pass `renderer` too when it has clipping planes or a logarithmic depth buffer: the recorder reads only these two from it. A material is written down when it is first seen, so load textures before the first frame, and do not change these settings during the film. For `depth.fight` add `header: { depth_bits: 24 }`. Tested in the same browser with an environment map, a light map, a playing video texture and `alphaTest` leaves: the boxes of boxes and planes agreed with the pixels to 1.5 px. Not recorded: shader effects, post-processing, line and point objects. Skinned meshes use three's own bounds; without them the bone hull is used and the note says so.

## Blender

```
blender -b scene.blend -P recorders/blender/record.py -- out.jsonl [--fps N] [--from S] [--to S] [--size WxH] [--camera NAME]
```

Writes the camera (projection from Blender's own `calc_matrix_camera`, depth of field), mesh-like objects by the bounds of the evaluated object, plain meshes whole, materials from the node tree (principled colour, emission, image textures and whether the file exists; the old blend modes Clip and Hashed as holes), lights, armatures with one-axis joint limits. Z is up.

Time: `--from` and `--to` are seconds of the scene (converted with the scene frame rate); `--fps` only says how often a sample is taken, so `--fps 12` on a 24 fps scene takes every second frame and keeps the duration. A time between two scene frames is set with a subframe.

**Tested in Blender 5.2.2 LTS.** `blender/test/real_blender_scene.py` builds a scene (an animated cube with a missing texture, a child parented to it, a camera that moves, changes its lens and focuses on an object, a lamp that goes out, a mesh bent by an armature with a one-axis limit, leaves cut out by a clipped, a dithered and a mixed material, a blended pane, a subdivided shape, a text, things hidden in different ways), records it, renders every object on its own with Cycles and compares: 33 boxes in three frames. No pixel lay more than 1.5 px outside of its box, and boxes of plain meshes were as tight as that. The recorded focus distance gave the same picture as the focus object. `python3 -B recorders/blender/test/test_real_blender.py` runs it when `blender` is on the PATH or `VIDEO2PROOF_BLENDER` names the program, and is skipped with a message when not. `blender/test/test_record.py` tests the logic against a stand-in for `bpy` and needs no Blender.

An object that is hidden in the viewport only is recorded, since the render shows it; the recorder shows it while it reads the scene and hides it again. An alpha that comes from a picture, or a mix with a transparent shader, is written as holes; an even alpha under 1, or the render method Blended, as see-through. A subdivided shape is measured with the levels of the viewport. Not tested: other versions of Blender, geometry nodes, particles, cameras switched by timeline markers, rotation limits on more than one axis (not written; the film format has one twist axis).

## glTF, GLB and video

```
video2proof record scene.glb -o film.jsonl [--fps N] [--from S] [--to S] [--size WxH] [--camera NAME] [--animation NAME]
video2proof check scene.glb [--animation NAME]      video2proof check clip.mp4
```

glTF: scene graph, step, linear and cubic-spline animation, perspective and orthographic cameras, skins (exact bounds in every pose up to 100 000 vertices), morph weights (bounds widened by the sum of |weight| times the largest offset), punctual lights, materials, textures. Buffers come from the GLB chunk, a base64 data URI or a file below the folder of the glTF; no other file or address is opened. All animations of the file play together, to the end of the longest: some exporters write one for each object. `--animation NAME` plays one only (`--animation "#2"` the second, when it has no name), and the header notes name those that are left out. When two animations set the same thing of one node to different values, such as the walk and the run of a figure, the file is refused with a list of their names. Not read: Draco and meshopt geometry (the node keeps the accessor bounds and has no mesh), KHR animation pointers (counted in the notes), MAT2 and MAT3 accessors, cameras that switch during the film.

Sound: when the video has a sound track, the first one is measured too and becomes the line `sound` of the film ([FORMAT.md](../docs/FORMAT.md), section 9). A film from another recorder can get that line as well: record the finished video, and put its `sound` line before the first sample (`film.sound(line)` in both writers).

Video: MP4, MOV, WebM and Matroska, told by their content. A manifest, a playlist or a list of files is refused, and so is a movie that keeps its pictures in another file. Needs `ffmpeg` and `ffprobe` on the PATH; the error says so if they are missing. For each frame: a 16-column grid of mean relative luminance, the share of pixels at luma 255 and at 0, the mean luma change from the frame before, and the mean luma of tiles of a thirtieth of the width. Only the `pixel.*` checks can use it. A masked glTF material (`alphaMode` MASK) is written with holes, and one with transmission as transparent. A pixel's luma is the Rec. 709 weighting of its sRGB codes, rounded to 8 bits.
