# Examples

Each one makes a small scene in this repository and writes a film or a file that video2proof reads. The results below are what the recorders and the checks printed when this was written, with the 41 checks of version 0.1 (most skip for want of a camera, pixels or intent).

| example | run | what video2proof finds |
|---|---|---|
| `canvas2d/poster.mjs` | `node examples/canvas2d/poster.mjs out.jsonl` then `video2proof check out.jsonl --profile vertical` | FAIL `box.apart`, `box.frame`, `text.font`; UNSURE `text.contrast` and `text.safe` (without a real context the text boxes are estimates, so those checks say unsure instead of guessing). The faults are planted |
| `canvas2d/page.html` | `python3 -m http.server 8000` in the top folder, then open http://127.0.0.1:8000/examples/canvas2d/page.html and press the button | nothing: a clean page that saves its own film |
| `three/orbit.mjs` | `VIDEO2PROOF_THREE=path/to/three.module.js node examples/three/orbit.mjs out.jsonl` | FAIL `cam.solid`: the camera is inside the box from 0.833 s to 1.2 s |
| `gltf/make_glb.mjs` | `node examples/gltf/make_glb.mjs` then `video2proof check examples/gltf/spin.glb` | nothing: a clean animated glTF (4 checks ran and passed, the rest skip) |
| video | `ffmpeg -f lavfi -i testsrc=s=320x180:r=25:d=2 -pix_fmt yuv420p t.mp4` then `video2proof check t.mp4` | nothing: seven `pixel.*` checks ran and passed, the rest skip (`pixel.rest` asks only films of 5 s or more, and there is no sound) |

The films that `video2proof demo` checks are here too:

```text
$ video2proof check examples/bad-2d.jsonl | grep -v -e fix: -e ^skip
FAIL  box.apart  0.000-1.600 s  line 3
      "bus" (900,1300 300x200) and "tree" (900,1000 120x500) overlap by 120.0 px, and were declared apart
FAIL  box.contact  0.000-3.000 s  line 3
      "crate" floats over "road" by 30.0 px, and was declared in contact (limit 1.0 px)
FAIL  box.frame  0.500-3.000 s  line 8
      "bus" reaches 500.0 px past the right edge of the frame and was declared whole
FAIL  box.hidden  0.000-3.000 s  line 3
      "sign" shows at most 25 percent of itself, and at least 60 percent was declared
FAIL  box.inside  0.000-3.000 s  line 3
      "label" (120,902 500x49) reaches 120.0 px past the right edge of "card" (100,880 400x100), and was declared inside
FAIL  box.opaque  0.000-3.000 s  line 3
      "card" has an alpha of 0.50 at most, and was declared opaque (at least 0.95)
FAIL  box.size  0.000-3.000 s  line 3
      "bird" is 40.0 px tall in the frame, and at least 96.0 px (0.05 of the frame height) was declared
FAIL  text.contrast  0.000-3.000 s  line 3
      "Next one at ten" has a contrast of 2.06:1 at best on 100 percent of its box, and 3:1 is the least for large text
FAIL  text.contrast  0.000-3.000 s  line 3
      "Seats at the front" has a contrast of 1.28:1 at best on 24 percent of its box, and 3:1 is the least for large text
FAIL  text.font  0.000-3.000 s  line 3
      "Leaves at nine" is set in Poster, which was not there, so another font was drawn
FAIL  text.overlap  0.000-3.000 s  line 3
      "Leaves at nine" and "Platform 4" overlap by 41.0 px (90,343 360x41), and 16.0 px is the most for font sizes 96.0 and 64.0
FAIL  text.safe  0.000-3.000 s  line 3
      "Tickets on board" reaches 408.0 px past the bottom of the safe zone 64,268 952x980 (from the film)
FAIL  62 checks: 6 pass, 11 fail, 0 info, 0 unsure, 45 skip; 0 waived
```

```text
$ video2proof check examples/bad-3d.jsonl | grep -v -e fix: -e ^skip
FAIL  cam.roll  0.000-2.000 s  line 17
      the camera leans by 5.00 degrees (limit 1.00)
FAIL  cam.solid  0.933-0.967 s  line 26
      the camera passes through solid "pillar", 0.025 m from its nearest face at 0.950 s
FAIL  light.none  0.000-2.000 s  line 17
      nothing gives light, so "coin" and 5 more are black
FAIL  rig.length  0.000-2.000 s  line 17
      the bone to "foot" is 10.0 percent longer than at rest (limit 1.0)
FAIL  spin.alias  0.000-2.000 s  line 17
      "node:coin" moves 1.50 repeats a frame (5 fold, 3 turns a second at 10 fps) and seems to flip to and fro
FAIL  texture.missing  0.000-2.000 s  line 17
      texture "clay.png" (map) of material "clay" did not load, on "statue"
FAIL  touch.gap  0.000-2.000 s  line 17
      "joint:guide/foot" on "ground:floor" floats by 0.2000 m (limit 0.0200)
FAIL  touch.slide  0.100-2.000 s  line 18
      "joint:guide/foot" on "ground:floor" slid 0.4750 m from where it landed (limit 0.0200), worst at 1.900 s
FAIL  view.frame  0.000-2.000 s  line 17
      no part of "node:lamp" is in the picture: it lies 38.444 m beyond the right edge, worst at 1.900 s
FAIL  view.hidden  0.000-2.000 s  line 17
      at most 0.0 percent of "node:vase" is seen (limit 60.0)
FAIL  view.size  0.000-2.000 s  line 17
      "node:coin" is 1.87 percent of the frame tall (limit 20.00), worst at 0.000 s
FAIL  62 checks: 6 pass, 11 fail, 0 info, 0 unsure, 45 skip; 0 waived
```

```text
$ video2proof check examples/bad-sound.jsonl --loudness ebu-r128 | grep -v -e fix: -e ^skip
FAIL  sound.cue  8.000-8.150 s  line 3
      the cue "knock" at 8 s: its sound begins 150 ms after it (60 is the most)
FAIL  sound.loud  0.000-11.000 s  line 3
      the film is at -15.5 LUFS, over the limit of -22 that goes with the -23 LUFS of ebu-r128
FAIL  sound.peak  9.500-9.600 s  line 3
      the wave reaches 1.2 dBTP (-1 is the most); 2 tenths of a second are over it
INFO  sound.click  9.500-9.505 s  line 3
      one sample jumps 46 dB farther than any near it (26 is the most)
INFO  sound.clip  9.500-9.600 s  line 3
      9 samples on end at or over full scale (3 make a flat top)
INFO  sound.gap  4.000-6.600 s  line 3
      silence for 2.6 s, and then it goes on (2 s is the most)
INFO  sound.length  11.000-12.000 s  line 3
      the sound ends 1.00 s before the picture (0.25 s is the most)
INFO  sound.start  0.000-1.400 s  line 3
      the first sound comes at 1.40 s (1 s is the most)
INFO  sound.stop  3.980-4.000 s  line 3
      the sound falls by over 60 dB in 20 ms and stays away, and it had been going on evenly
FAIL  62 checks: 0 pass, 3 fail, 6 info, 0 unsure, 53 skip; 0 waived
```

```text
$ video2proof check examples/bad-person.jsonl | grep -v -e fix: -e ^skip
INFO  human.joint  0.400-0.700 s  line 13
      the left knee of walker is bent the wrong way by 70 degrees (15 is the most), worst at 0.500 s
INFO  human.slide  1.250-1.650 s  line 30
      both feet of walker slide, 0.36 of a leg while it stands or walks (0.06 is the most), worst at 1.600 s
INFO  rig.snap  1.000-1.050 s  line 25
      "RightLowerArm" of walker turns 46 degrees away for one pose and comes back, where 0.0 are usual
INFO  rig.through  0.850-1.350 s  line 22
      the left forearm of walker lies in "table": its bone is 0.060 m from coming out, 0.24 of its length (0.1 is the most), worst at 1.250 s
PASS  62 checks: 0 pass, 0 fail, 4 info, 0 unsure, 58 skip; 0 waived
```

Blender: see `recorders/README.md` and `recorders/blender/test/real_blender_scene.py`.
