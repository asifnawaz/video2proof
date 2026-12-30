# video2proof

Give video2proof a video that was made by code, as a recording of what was drawn or as the finished file, and it gives back a list of the faults that it can prove, each with its seconds and its place in the picture.

It works them out from geometry, colour and time, not from opinion. A recording holds the 2D operations or the 3D scene over time; from a video file it reads the frames and the sound.

It does not judge taste. It says "this text leaves the safe zone from 0.000 to 3.000 s" or "the camera passes through the pillar at 0.950 s", and it says UNSURE or SKIP when the recording cannot settle a law.

Status: version 0.2, early. There are 62 checks for 2D, 3D, pixels and sound ([docs/CHECKS.md](docs/CHECKS.md)), and recorders for canvas 2D, three.js, Blender, glTF and video files. See [What does not work](#what-does-not-work) before you rely on it.

## A real result

```text
$ video2proof check examples/bad-2d.jsonl --only text.safe,text.contrast,box.contact
FAIL  box.contact  0.000-3.000 s  line 3
      "crate" floats over "road" by 30.0 px, and was declared in contact (limit 1.0 px)
      fix: move a so that its lower edge meets the top of on, or end the contact before it lifts
FAIL  text.contrast  0.000-3.000 s  line 3
      "Next one at ten" has a contrast of 2.06:1 at best on 100 percent of its box, and 3:1 is the least for large text
      fix: darken or lighten the text or what lies under it, or put a plain layer between them
FAIL  text.contrast  0.000-3.000 s  line 3
      "Seats at the front" has a contrast of 1.28:1 at best on 24 percent of its box, and 3:1 is the least for large text
      fix: darken or lighten the text or what lies under it, or put a plain layer between them
FAIL  text.safe  0.000-3.000 s  line 3
      "Tickets on board" reaches 408.0 px past the bottom of the safe zone 64,268 952x980 (from the film)
      fix: move the text in, make it smaller, or break the line
FAIL  3 checks: 0 pass, 3 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

```text
$ video2proof check examples/bad-3d.jsonl --only cam.solid,touch.gap,light.none
FAIL  cam.solid  0.933-0.967 s  line 26
      the camera passes through solid "pillar", 0.025 m from its nearest face at 0.950 s
      fix: move the camera path around the solid, or take the mark solid off a thing that is hollow. If the picture cuts there, declare the cut (cuts in the header, or cut(t) of the recorder)
FAIL  light.none  0.000-2.000 s  line 17
      nothing gives light, so "coin" and 5 more are black
      fix: add a light or an environment map, use a material that needs no light, or declare the time as dark in the intent
FAIL  touch.gap  0.000-2.000 s  line 17
      "joint:guide/foot" on "ground:floor" floats by 0.2000 m (limit 0.0200)
      fix: move the foot, or its target for inverse kinematics, onto the surface; set offset to the height of the joint over the sole; or shorten the time of the contact
FAIL  3 checks: 0 pass, 3 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

With all checks, the same two films and the same films with the faults repaired:

```text
$ video2proof check examples/bad-2d.jsonl | tail -1
FAIL  62 checks: 6 pass, 11 fail, 0 info, 0 unsure, 45 skip; 0 waived
$ video2proof check examples/good-2d.jsonl | tail -1
PASS  62 checks: 17 pass, 0 fail, 0 info, 0 unsure, 45 skip; 0 waived
$ video2proof check examples/bad-3d.jsonl | tail -1
FAIL  62 checks: 6 pass, 11 fail, 0 info, 0 unsure, 45 skip; 0 waived
$ video2proof check examples/good-3d.jsonl | tail -1
PASS  62 checks: 17 pass, 0 fail, 0 info, 0 unsure, 45 skip; 0 waived
```

A check is skipped when the film lacks what it needs: a 2D film has no camera, so the 3D checks have nothing to test. The report names the reason for each.

The verdict of a film is FAIL if any check failed, else UNSURE if any check could not decide, else PASS if any check passed or gave INFO, else SKIP. Exit code 0 means no FAIL (also when the verdict is UNSURE; `--strict` turns that into 1), 1 means a FAIL, 2 means wrong use or an unreadable file, 3 means an error inside video2proof.

## Install

There is no release on a registry yet. Build it from this folder. You need Rust 1.92 or later and no other tool.

```sh
cargo install --path crates/cli
```

This installs one program, `video2proof`, with only `serde` and `serde_json` as outside crates. `ffmpeg` 5.1 or newer (with `ffprobe`) is needed to check a video file, and Node to use the JavaScript recorders.

## Your first check in five minutes

1. `video2proof demo` checks a bad 2D film, a bad 3D film, a bad sound and a person who walks badly, all built in. The faults are there on purpose; `video2proof demo --write DIR` saves the films.
2. The same films are in [examples/](examples/) as plain text. Look at one with `head -c 600 examples/bad-2d.jsonl`, and check it with `video2proof check examples/bad-2d.jsonl`.
3. Ask what a check means:

```text
$ video2proof explain text.contrast
text.contrast  Text differs from what lies under it  (can report FAIL)

law     Settled text that is meant to be read now has no tenth of its ink box on which its WCAG contrast ratio against what lies under it is under 3.
limit   min_ratio = 3 ratio  WCAG 2.2 SC 1.4.3, large text (18 point, or 14 point bold). The user's own number replaces it and turns the INFO band into a FAIL limit
limit   info_ratio = 4.5 ratio  WCAG 2.2 SC 1.4.3, all other text. A film has no points, so whether a text is large is not known: a ratio from min_ratio up to this is INFO unless the user stated min_ratio
limit   share = 0.1 of the ink box  a tenth of the letters is a word, not a speck (choice)
limit   hold = 0.3 s  shorter moments are part of a move (choice)
limit   faint = 0.3 alpha  WCAG 2.2 SC 1.4.3 leaves out pure decoration. A text that never gets over this alpha is taken as such, and only gives INFO (choice)
needs   2D operations (ops)
proof   Layers are composited on sRGB codes, as a canvas does. The ink box, cut to the frame, is cut along the edge of every layer under it; a layer with an outline is first cut into rectangles that it covers and small ones that the outline crosses. In each cell the ground is a colour known as a range per channel (a solid layer gives one value, a gradient the range that it has under the text, an unknown paint everything). Luminance rises with each channel and contrast is monotone in each luminance, so the best contrast a cell can have is exact in the range. A FAIL needs the best case of cells holding the share of the ink box to be under the limit; where only the worst case is under it the answer is UNSURE.
limits  WCAG leaves out decoration, logos and controls that are off, and a film does not say which text is one. So a low contrast is told as INFO, not FAIL, for: a text that never gets over the alpha faint; a text without a letter or a number (a big quote mark); a text with one at least 2.5 times smaller over it that reads well (a big number behind a heading); a text that never gets to an alpha of 0.95 and would read well at 1 (a watermark, a line that is not sung yet); and a text that later comes to read well, for as long as it takes to read it, because its own colour changes or that of the thing it stands on, smaller than half the frame (a button that is off, a placeholder that gives way to what is typed). Any other text is judged by what the viewer gets. It must be readable for as long as it takes to read it (hold, or 20 characters a second) at one time, or every moment at which it is hard to read is a FAIL. Before that time and after it, two things are told apart. It is not shown where it has the colour of its ground: a contrast up to 1.05 and no channel more than 8 codes apart, on all but a hundredth of its box (choice: at 1.10 a big pale title is seen). Before it has been read that is INFO, however long it lasts, when it comes to be readable because the text or a thing under it moves or fades, and UNSURE when it can be read from one frame to the next: a cut to another scene and a ground that comes too late are the same in the film. A change more than 8 times as large as the change next to it is such a jump, also when the thing drifts or creeps on after it (choice: an exponential ease-out over four frames has 5.7). After it has been read it is INFO, and may come at once. The message says until when it is not visible, for how long, and when it is faint for hold seconds or longer in between. Otherwise the text is seen and not readable: that is INFO for a second in one stretch (choice: a slow slide or wipe takes less) when what makes it readable, or ends that, moves or fades, and a FAIL when it is longer or comes from one frame to the next. A film with few samples does not tell how a text comes in or goes, and gives UNSURE. A real fault of one of these kinds is told as INFO only: a title that is white on white for three seconds after it was read is not reported as a fault. A soft shadow or glow that carries the letters gives UNSURE; an outline that is wide enough (4 percent of the font size on each side) is what the letters are read against. When a text is drawn twice in one place, the last copy counts. A text over text of its own colour is left to text.overlap. A solid layer painted over the text hides its cells from the count; one that lets light through and lies over all of the text takes light from it, like a fade; any other later layer makes its cells possible only, and where it is a known colour that lets light through (rain, confetti) no larger share than its own shapes cover. An unknown blend mode or effect makes the ground unknown. With more than 500 things over and under one text the answer is UNSURE. Decided at the samples; a sample holds until the next. Without header.background the ground under everything is unknown.
fix     darken or lighten the text or what lies under it, or put a plain layer between them

To change a limit, write in video2proof.toml:
[check."text.contrast"]
min_ratio = 3
```

4. Record your own video. Pick the way that fits how you draw:

| you draw with | do |
|---|---|
| canvas 2D | wrap the context with `recorders/js/canvas2d.mjs` |
| three.js | give the scene and the camera to `recorders/js/three.mjs` |
| Blender | `blender -b scene.blend -P recorders/blender/record.py -- film.jsonl` |
| anything that saves glTF or GLB | `video2proof check scene.glb` (all its animations play together; `--animation NAME` picks one) |
| anything that saves a video file | `video2proof check clip.mp4` (the `pixel.*` and `sound.*` checks can run) |
| something else | write the film: `recorders/js/film.mjs` or `recorders/python/film.py` help, [docs/FORMAT.md](docs/FORMAT.md) is the format, and the smallest film is five lines |

A page in a browser has no folder to write to. Let it make the text of the film with `rec.film().toJSONL()`, and then either offer it as a download or fetch it from the script that drives the browser (`page.evaluate` in Playwright or Puppeteer). [examples/canvas2d/page.html](examples/canvas2d/page.html) does both; its first lines say how to open it. Import the recorder before any code that makes a `Path2D`: the shape of an earlier one cannot be known.

[recorders/README.md](recorders/README.md) has a short example for each way, and says what each one does not record.

5. Say what matters in your picture. video2proof does not guess which thing is the subject, which things touch and which stay apart. Without that intent, the checks that need it are skipped. It goes into the film or into `video2proof.toml` beside it:

```toml
profile = "vertical"          # the safe zone for text; or square, wide, or [safe] text = [x, y, w, h] in shares
loudness = "ebu-r128"         # how loud; or aes-td1008, apple-podcasts, spotify, or [check."sound.loud"] target = -16

[[subject]]
of = "op:bus"
frame = "whole"

[[contact]]
a = "op:crate"
on = "op:road"
from = 0
to = 3

[crop]                        # the film is also shown as this part of it
feed = "4:5"                  # cut from the middle, or [x, y, w, h] in shares

[player]                      # what the player draws over the picture
buttons = [0.86, 0.5, 0.14, 0.4]

[[cue]]                       # something is seen at 2.4 s, and its sound begins with it
at = 2.4
name = "door"

[[human]]                     # this rig has the body of a person, and this is the height of the ground
rig = "walker"
floor = 0
```

## How an agent uses it in a loop

[AGENTS.md](AGENTS.md) says this to the agent in its own terms:

1. Render, and make the film file.
2. Run `video2proof check film.jsonl --format json`.
3. Read `checks[].findings[]`: each has `check`, `level`, `from`, `to` (seconds), `seen` (what), `measured`, `limit` and a `message`. The `fix` of the check says what to change.
4. Change the code, render again, check again. Stop when the exit code is 0 and no check you care about is SKIP or UNSURE.

Here is the loop run for real on the bad 2D film. The "agent" is a short script with one repair for each check ([docs/examples/fix.mjs](docs/examples/fix.mjs)); it changes the film, where a real agent changes its drawing code:

```text
$ video2proof check examples/bad-2d.jsonl --format json | jq -r '.checks[].findings[] | "\(.check) \(.level) \(.from)-\(.to) s \(.seen[0].id)"'
box.apart FAIL 0.0-1.6 s op:bus
box.contact FAIL 0.0-3.0 s op:crate
box.frame FAIL 0.5-3.0 s op:bus
box.hidden FAIL 0.0-3.0 s op:sign
box.inside FAIL 0.0-3.0 s op:label
box.opaque FAIL 0.0-3.0 s op:card
box.size FAIL 0.0-3.0 s op:bird
text.contrast FAIL 0.0-3.0 s op:faint
text.contrast FAIL 0.0-3.0 s op:label
text.font FAIL 0.0-3.0 s op:title
text.overlap FAIL 0.0-3.0 s op:title
text.safe FAIL 0.0-3.0 s op:low
$ video2proof check examples/bad-2d.jsonl --format json | node docs/examples/fix.mjs examples/bad-2d.jsonl /tmp/video2proof-fixed.jsonl
changed the film for: box.apart, box.contact, box.frame, box.hidden, box.inside, box.opaque, box.size, text.contrast, text.font, text.overlap, text.safe
$ video2proof check /tmp/video2proof-fixed.jsonl > /tmp/video2proof-fixed.txt; echo "exit $?"; tail -1 /tmp/video2proof-fixed.txt
exit 0
PASS  62 checks: 17 pass, 0 fail, 0 info, 0 unsure, 45 skip; 0 waived
```

## A 3D example

A 3D film holds meshes, materials, nodes (the things in the scene, with a bounding box and perhaps the mark `solid`), and for each sample the camera, the node matrices and the lights. Matrices are column-major, as in glTF and three.js. This is the `bad-3d` film, cut down to the lines that matter here (the full file is [examples/bad-3d.jsonl](examples/bad-3d.jsonl)):

```jsonl
{"type":"header","format":1,"size":[1920,1080],"fps":10,"duration":2,"sampling":"frames","delta":true,"clip_z":"neg_one_one","depth_bits":24}
{"type":"mesh","id":"pillar","positions":[[-0.3,0,-0.025],...],"triangles":[[0,2,3],...]}
{"type":"node","id":"pillar","bounds":[[-0.3,0,-0.025],[0.3,3,0.025]],"mesh":"pillar","solid":"box"}
{"type":"sample","t":0.9,"camera":{"id":"main","view":[...],"proj":[...],"near":0.1,"far":100}}
{"type":"sample","t":1,"camera":{"id":"main","view":[...],"proj":[...],"near":0.1,"far":100}}
```

The camera moves 0.15 m between those two samples. Its straight path crosses the 5 cm thick pillar, and `cam.solid` finds the crossing between 0.933 and 0.967 s, even though no sample is inside the pillar. The proof uses a speed bound for the camera and the solid, so a thin solid cannot slip between frames (see [docs/checks/cam.solid.md](docs/checks/cam.solid.md)).

## What is checked

[docs/CHECKS.md](docs/CHECKS.md) lists all 62 checks, with one page for each: its law, its limits and where they come from, why a finding is right, what it cannot see, and a real run. A check can say FAIL only if it has a stated law, a test on a known-good and a known-bad film, and a property test against a slow second method. Otherwise it is at most INFO. A check that tested nothing says SKIP, never PASS.

## What does not work

Plainly, as of this version:

- **It sees only what the recorder wrote.** In 3D: no shader effects, no post-processing, no lines or points. A material with a shader of its own, holes, or no depth write leads to UNSURE where it matters.
- **A plain video file gets only the checks of pixels and sound**: eight of the picture (flashes, freeze, black, burnt highlights, a picture shown twice inside a move, and how much of it moves: still, dull, never at rest) and, when it has a sound track, seven of the sound (true peak, clipping, a late start, long silence, a sound that breaks off, a click, and a sound and picture of different length). Loudness needs a target, and a sound that belongs to a picture has to be declared.
- **Most sound checks only warn.** Nobody can prove from a file that a silence or a hard stop was not wanted, so they give INFO until you state a number. They hear no words, no wrong note and no ugly mix. The page of each check in docs/checks says on what it was tried. video2proof does not read text or shapes back out of pixels.
- **The checks on people only warn.** `human.joint` and `human.slide` ask only a rig that you declare human, and judge its feet only while it stands or walks. `rig.through` finds an arm or a leg inside a thing that is marked solid, by the line of its bone. Balance, a hand that goes through a thing, and a person who floats are not found; for a foot on the ground declare a contact.
- Most checks for subjects, contacts and pairs need intent that you declare. Without it they are SKIP.
- Text that passes through (a slide-in, credits, a ticker) is not held to the safe zone. A caption word that is drawn again over the wrong place of its own line is not found.
- A film does not say which text is decoration, a watermark or a button that is off. Text that looks like one of these (`video2proof explain text.contrast` lists them) gets INFO for low contrast, so a real fault of that kind is told as INFO only. The same holds for a text with exactly the colour of its ground before or after the time in which it can be read.
- A picture under a text, a soft glow round it, and blend modes other than normal have colours that no recording holds: `text.contrast` says UNSURE there. So does `view.hidden` when a thing with holes is in front, or when a subject is known by its bounds only and a part of them is covered.
- glTF: animated colours, lenses and lights stand still, and the report says so. When two animations move one thing in two ways, the file is refused until you pick one.
- A hard cut made by moving one camera must be declared, or the camera seems to fly: `cam.solid` may then fail.
- Solids are boxes. Contacts in 2D know flat tops only.
- The canvas and three.js recorders were compared with the pixels of one real browser (Microsoft Edge 159, software GL), on small pages. The Blender recorder was compared with rendered pixels in one version, Blender 5.2.2 LTS.
- **A frame with thousands of texts takes seconds.** One frame with 2,000 texts that all lie on each other took about 4 s, one with 5,000 about 13 s; 500 of them in different colours took about 4 s too. Ordinary films take about 0.1 s or less, and one-minute films with 40 labels, 60 trees or a rain of confetti one to two seconds of processor time.
- A video takes longer than ffmpeg alone needs to decode it. One minute of H.264 video took 2.3 s at 1280 x 720 and 4.3 s at 1080 x 1920, where ffmpeg 8.0.1 alone, decoding the same file to nothing, took 0.6 s and 1.5 s. In processor time that is 10 s and 21 s against 4 s and 9 s. This is the best of four runs on an AMD Ryzen 9 7900 (12 cores, 24 threads) under Linux that was busy with other work. A video that takes more than an hour to read is refused, and so are videos over 24 hours, 200,000 pictures or 36 million pixels a picture.
- Before a release there are open points: see [docs/DESIGN.md, section 11](docs/DESIGN.md#11-before-a-public-release).

## What is not tested

It was built and tested on one Linux computer. Not tested, so do not take it for granted:

- macOS and Windows. That includes that ffmpeg stops there when video2proof is killed.
- Browsers other than Microsoft Edge 159, and drawing on a graphics card: the browser drew in software.
- Versions of Blender other than 5.2.2 LTS, and of ffmpeg other than 8.0.1.
- Films over one minute.
- Video files that come close to the limits named above (24 hours, 200,000 pictures, 36 million pixels a picture, an hour to read).
- A slower computer with very heavy scenes. One minute of 600 raindrops over two texts took about 4 s here, and up to 5.2 s when the computer was busy.

## More

- [docs/FORMAT.md](docs/FORMAT.md): the film format. [docs/DESIGN.md](docs/DESIGN.md): the contract behind the checks.
- [docs/WRITING_A_CHECK.md](docs/WRITING_A_CHECK.md), [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), [CHANGELOG.md](CHANGELOG.md).
- [docs/INSPIRATION.md](docs/INSPIRATION.md): ideas taken from other projects, with their licences. No code was copied.

Every output on this page is made by running the command; a test fails when the program says something else.

Licence: MIT.
