# Changelog

All notable changes are written here. The format follows Keep a Changelog; versions follow semantic versioning, with 0.x meaning the film format and the check list may still change.

## Unreleased: 0.2.0

### Added

- `text.last`: when texts that came one after another leave together, the ones that came last must have been settled long enough to be read. A caption page that is taken away just after its last word appeared passed every check before, since `text.time` judges each text alone. INFO with its default limit of 0.25 s for each word, FAIL with your own. A word that lights up over a line that already stands counts as read with the line, and single letters are left out.
- `frame.seam`: two backdrops of nearly one colour that meet in a level line across the upper part of the frame, or a gradient that changes its colour at once there. It reads the operations, not the pixels, and compares both sides in 40 places over the width (CIE76). INFO with its default step of 3.5, FAIL with your own.
- `pixel.still`, `pixel.dull` and `pixel.rest`, for a video file: how much of the picture moves, told as a share of its tiles and not as a mean, so one flickering spot or the noise of a codec does not hide a dead picture. `pixel.still`: under 0.2 percent of the picture changes, or one tile of it, for 2 s. `pixel.dull`: only small changes for 10 s. `pixel.rest`: a film of 5 s or more has no calm second at all. All three are INFO, and `pixel.freeze` is as it was.
- Nine checks of sound, for a video file with a sound track. `sound.loud`: the loudness by ITU-R BS.1770-4 against a target that you state or a published one that you name; without one it only tells the number. `sound.peak`: the true peak. `sound.clip`: flat tops at full scale. `sound.start`, `sound.gap`, `sound.length`: a sound that begins late or never, long silence, a sound and a picture of different length. `sound.stop` and `sound.click`: a sound that breaks off, a single sample that jumps. `sound.cue`: a sound that you declare to belong to a picture comes with it (EBU R37: at most 40 ms before, 60 ms after). Only `sound.cue`, and the first two with a target, give FAIL by themselves; the others give INFO until you state a number. Limits on a level are counted from the level of the film itself, so it may be turned up or down.
- `text.crop`: text that a second crop cuts or leaves out. `[crop]` in video2proof.toml names the crops, as a ratio ("4:5", cut from the middle) or as a rectangle. `text.player`: text under a part of the frame that a player draws over, which `[player]` names. No rectangle of any app is built in. Both FAIL, since both are declared.
- `pixel.held`, for a video file: a picture that is shown again inside an even move, as when a frame was dropped, or 24 pictures a second were turned into 30 by repeats. It compares how long a picture stands with those around it, so animation on twos passes, and it names an even pattern. A black or plain picture does not count, and a film that has no rhythm of its own, as a screen recording can be, is SKIP. INFO.
- `rig.snap`, for any rig: a joint that turns away for one single pose and comes back, as a wrong key or a flip of a solver makes it. `human.joint` and `human.slide`, for a rig that `[[human]]` declares to be a person: a knee or an elbow bent too far, a knee bent the wrong way, and a person who stands or walks while neither foot holds. The joints are found by the names that common rigs use, or are named by you. All three are INFO.
- `rig.through`, for any rig whose joints have the names of arms or legs: an upper arm, a forearm, a thigh or a shin that lies in a node marked `solid`. It measures the line of the bone, as a share of its length, so no size is assumed. A thing that is carried and a thing that holds most of the body are left out. INFO. That makes 62 checks: 45 that can report FAIL and 17 that report INFO.
- Films: a line `sound` with what was measured in the sound, on a clock of its own (docs/FORMAT.md, section 9), and `cues` and `humans` in the intent, `[[cue]]` and `[[human]]` in video2proof.toml. A film recorded earlier has no such line, and the sound checks are SKIP there. An earlier version of the program refuses a film with it and names the line.
- `--loudness NAME` and `loudness = "NAME"` in video2proof.toml: `ebu-r128`, `aes-td1008`, `apple-podcasts` or `spotify`, each from a document that says so. A service that publishes no number has no profile.
- `video2proof demo sound` and `video2proof demo person`, and four more demo films.
- Films: `pixels.tiles`, the mean luma of tiles of a thirtieth of the width, written by the video recorder. A saved film of a video gets nearly twice as large: one minute of 1080 x 1920 at 30 frames a second went from 15.8 MB to 28.8 MB. `check` on a video file saves none. A film recorded earlier has no tiles, and the three new checks are SKIP there.
- video2proof.toml: `[ignore]` names parts of the picture that the checks on tiles leave out, such as the place of the subtitles. The report names them.

### Changed

- Reports in JSON and SARIF give seconds to the millionth and measured values to nine digits: 9.575, not 9.575000000000001.
- `sound.click`: three or more clicks within 2 s of each other, such as the ticks of a counter, are one finding with their number. One that is 10 dB larger than they are keeps its own.
- The canvas recorder names the call when a number is not finite: "ellipse() was given NaN (first at 5 s, drawing eye)". It only said that some number in the film was wrong. A bad number that spoils no operation, such as a colour with NaN in it, is a note in the report; it went by without a word before.

## 0.1.0

### Added

- Film format 1 (JSON Lines) for 2D operations, 3D scenes and decoded pixels, with a reader that names the line, the place and a likely fix for each error. See docs/FORMAT.md.
- 41 checks: 32 that can report FAIL, each with good, bad and property tests, and 9 that report INFO. Each has a golden film and a page in docs/checks.
- A certified interval solver, 3D maths, projection for three depth conventions, and WCAG colour contrast, all in `video2proof-core`.
- The runner, which lowers any finding above the grade of its law, and reports as text, JSON and SARIF 2.1.0.
- A reader for video2proof.toml with limits, profiles, intent and waivers. Unknown keys are errors.
- Command line: `check`, `explain`, `record`, `demo`. Exit codes 0, 1, 2 and 3.
- Recorders: canvas 2D and three.js (JavaScript), Blender (Python), glTF, GLB and video files (built in), and film writers for JavaScript and Python.
- Guard tests: every FAIL law needs its three tests; good demo films stay clean; 1600 altered films must not panic any check; every command shown in the docs is run and must print what the docs show.

### Changed after an outside test, before the first release

- `text.safe` holds only text that rests to the safe zone. A slide-in, credits and a ticker no longer fail. New limit `drift`.
- `text.overlap` leaves out the spoken word of a caption drawn again over its line, neighbouring single letters, and faint decoration. New limit `faint`.
- `text.contrast` gives INFO, not FAIL, for text that never gets over the alpha `faint`.
- `text.font`: a family that is listed more than once has loaded when one of its lines says so.
- `box.contact` measures sliding by the least movement of any point of the lower edge, so squash and stretch no longer fails.
- `light.none` has a `hold` of 1 s, times can be declared dark (`dark` in the intent), and a material may bring its own light.
- `depth.fight` and `view.hidden` answer UNSURE where a material has no depth test, no depth write, holes or a shader of its own.
- The film format has the material fields `depth_test`, `depth_write`, `holes`, `own_light` and `inexact`. The recorders for three.js, glTF and Blender write what they know of them.
- The three.js recorder knows the size of a playing video, light maps, environment maps of a material, displacement maps, clipping planes, and lights in hidden groups.
- glTF: an offset below 0 and a count that does not fit the file are refused. Notes of a recorder are shown in the report.
- The verdict of a film is UNSURE when no check failed and any check is UNSURE. It was PASS before.
- `pixel.flash` measures the area as WCAG 2.2 does: a quarter of any 10 degree field of view, and exactly a quarter passes. It took a quarter of the whole frame before, so it missed smaller flashing areas. New limit `field`.
- `text.contrast` works out colours only where they can matter. With more than 500 things over and under one text it says UNSURE.
- The canvas recorder follows `maxWidth` of `fillText` and `strokeText`. It wrote a box that was too wide before.
- The Blender recorder was run in Blender 5.2.2 and corrected: an object hidden in the viewport only is drawn; one in a collection that is not rendered is not; the distance to a focus object is measured along the line of sight; alpha from a picture and mixes with a transparent shader are holes; a subdivided shape has its own bounds, not those of its cage; a black world gives no light.
- The header of a film says `"format": 1`, and the JSON report has `tool` and `version`.
- The canvas and three.js recorders have a test in a real browser. The limits and licences that name a source were read at the source.
- Rust 1.92 is declared, the oldest version that was tested.

### Changed after a second outside test

- A video file is told by its content before `ffmpeg` starts, and only MP4, MOV, WebM and Matroska are taken. A DASH manifest or a list of files with the ending .mp4 made `ffmpeg` open files in other folders. A movie that keeps its pictures in another file is refused too. See SECURITY.md.
- glTF: all animations of a file play together. Only the first one was played before, so a fault in the others was missed. `--animation NAME` picks one, and what is left out is named. Two that move one thing in two ways are refused.
- Fonts are measured. `document.fonts.check` says true for a font that does not exist, so `text.font` passed it. `loaded` of a font may be left out, which gives UNSURE.
- The canvas recorder follows `Path2D` (calls, SVG path data, `addPath`), `putImageData` and `arcTo`. What it cannot follow is written as unknown and never proves a fault. A card drawn with a `Path2D` gave a false FAIL before.
- Rounded cards, pills, discs, rings and any other outline are known shapes: `text.contrast`, `text.hidden` and `box.hidden` measure the shape and not its box.
- `text.contrast` gives INFO for a watermark, a line that is not sung yet, a control that is off, a big quote mark and a big number behind a heading; `text.overlap` leaves such a number out.
- `text.safe` finds text that drifts or shakes past one side for all of its life. New limit `stay`.
- `text.font` gives INFO for a font that comes with some systems only. `text.time` tells a counter once, and leaves out the steps of text that is being typed.
- `frame.still` ends a still stretch at every change. It joined two of them over a change of one frame.
- `view.hidden` leaves out what cannot lie between the camera and the subject. One minute of film with one subject took 62 s and ended UNSURE; it takes under 0.1 s and passes.
- `depth.fight` gives UNSURE for two surfaces that look the same. `light.none` gives INFO for a film that is dark until a light comes on.
- `touch.gap` and `touch.slide` measure a node on a flat mesh or a box, and sinking is not told as sliding.
- `box.contact` gives UNSURE for a disc that moves along: it may roll.
- Every UNSURE says what is not known, and why.
- A set of 166 small films, good ones and ones with a planted fault, is kept in `regression/` and tested.
- The Blender recorder leaves no `__pycache__` behind. An example page shows how a film gets from a browser onto the disk.

### Changed after a third outside test

- Speed: one-minute films with 40 labels on a map, 60 trees or falling confetti need one to two seconds of processor time; they took 6 to 9. Outlines and shapes that do not change are kept from frame to frame, near things are found in sorted ends and a grid, and the checks run side by side. The report is the same, byte for byte, for any number of cores.
- A video is measured while `ffmpeg` decodes it, from its luma and colour planes. Luminance follows the exact rule of the colour standard now; the quick conversion of `ffmpeg` was up to 3 codes off.
- A gap in a video is one picture with its length (`frames` in the film format), not a row of copies. Videos over 24 hours, 200,000 pictures or 36 million pixels a picture are refused. `ffmpeg` 5.1 or newer is needed.
- `ffmpeg` ends with the program, also when the program is killed. A video that is not read after an hour is refused.
- `text.contrast` settles rain, confetti and other thin see-through things over a text by the area that they can cover. It counted the tiles around them, several times as much, and said UNSURE.
- `text.contrast` measures hollow and turned shapes by their outline: a text inside a border, or in the hole of a dimmed screen, is settled now. `text.overlap` settles turned text by its slanted boxes; where these enter each other it says UNSURE and by how much.
- `text.contrast` judges a text whose ground changes by what the viewer gets. It must be readable for its full reading time at one time, or it is a FAIL. A text with the colour of its ground is not visible: that is INFO before and after it is read, however long, and the message says until when; one that can then be read from one frame to the next is UNSURE. A text that is seen and cannot be read is INFO for a second in one stretch when it, or what it is read against, moves or fades, and a FAIL when that takes longer or comes at once. It gave INFO for all of these. The reason for an UNSURE names the thing whose edge runs through the text, and not the page behind it.
- An error text of ffmpeg or ffprobe is passed on without the memory addresses in it, and of a video with no pictures only the first line, so a broken video gives the same message on every run.
- `text.contrast` knows what a thick line covers: a text that lies wholly in one is read against its colour.
- `view.hidden`: a floor that a subject stands on is not in front of it. New limit `sole`.

### Not yet

- What docs/DESIGN.md, section 10, leaves out. The open points before a release are in its section 11.
