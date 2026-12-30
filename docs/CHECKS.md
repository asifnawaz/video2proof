# Checks

There are 62 checks in this version: 45 can report FAIL and 17 report INFO. Each has a page with its limits and their sources, why a finding is right, what it does not see, its tests and a real run. The table and the pages are written from what the program itself says (`video2proof explain --all`), and a test fails when they differ.

<!-- table -->
| check | grade | law |
|---|---|---|
| [`box.apart`](checks/box.apart.md) | FAIL | Two operations declared apart do not enter each other by more than tol. |
| [`box.contact`](checks/box.contact.md) | FAIL | The lower edge of a lies on the upper edge of on, within gap, with a over it, and does not slide along it by more than slide, from the start to the end of the contact. |
| [`box.frame`](checks/box.frame.md) | FAIL | A subject declared frame any shows some of itself inside the frame, and one declared frame whole stays wholly inside it. |
| [`box.hidden`](checks/box.hidden.md) | FAIL | A subject declared with min_visible shows at least that share of its area in the frame, not painted over by later operations. |
| [`box.inside`](checks/box.inside.md) | FAIL | The operations of a stay inside the region of b, to within tol, while both are drawn. |
| [`box.opaque`](checks/box.opaque.md) | FAIL | The most opaque operation of a subject declared opaque has an alpha of at least 0.95, except for moments shorter than hold. |
| [`box.size`](checks/box.size.md) | FAIL | A subject declared with min_height is at least that share of the frame height tall, in the part that is in the frame. |
| [`cam.jerk`](checks/cam.jerk.md) | INFO | The camera does not change its acceleration at a stroke. |
| [`cam.near`](checks/cam.near.md) | FAIL | The near plane does not cut the surface of a subject inside the picture. |
| [`cam.roll`](checks/cam.roll.md) | FAIL | The camera stays level within max_roll_deg. |
| [`cam.solid`](checks/cam.solid.md) | FAIL | The camera is never inside a solid, and does not pass through one between two frames. |
| [`depth.fight`](checks/depth.fight.md) | FAIL | Two surfaces that look different do not share one step of the depth buffer where they are seen. |
| [`frame.blank`](checks/frame.blank.md) | INFO | The frame does not stay without a visible operation for as long as blank seconds. |
| [`frame.seam`](checks/frame.seam.md) | FAIL | In the upper part of the frame no straight level line runs over most of the width, for hold seconds, at which one backdrop gives way to another whose colour is a little different. |
| [`frame.still`](checks/frame.still.md) | INFO | The operations of the frame do not stay exactly the same for as long as still seconds. |
| [`human.joint`](checks/human.joint.md) | INFO | In a rig that is declared human, no knee is bent over knee degrees and no elbow over elbow degrees, and no knee is bent over back degrees toward the side to which the toes point. |
| [`human.slide`](checks/human.slide.md) | INFO | While a person stands or walks and a foot is flat on its lowest level, one of the two feet holds its place: they do not both go on, for 0.15 s or more, over more than far along the ground. |
| [`lens.focus`](checks/lens.focus.md) | FAIL | A subject declared sharp has a part that is in focus. |
| [`light.none`](checks/light.none.md) | FAIL | While a material that needs light is drawn, something gives light, apart from moments shorter than hold, a dark start and times that are declared dark. |
| [`line.cross`](checks/line.cross.md) | FAIL | A cut keeps the camera on its side of the declared line of action. |
| [`move.jump`](checks/move.jump.md) | INFO | An operation with an id does not move by more than share of the frame diagonal from one frame to the next, with no cut between. |
| [`move.pop`](checks/move.pop.md) | INFO | A node does not jump, appear or vanish in the picture from one frame to the next with no cut. |
| [`pixel.black`](checks/pixel.black.md) | INFO | The picture is not black: 99 percent or more of the pixels are not at code 0 for as long as hold seconds. |
| [`pixel.clip`](checks/pixel.clip.md) | INFO | Highlights are not burnt out: 10 percent or more of the pixels are not at code 255 for as long as hold seconds. |
| [`pixel.dull`](checks/pixel.dull.md) | INFO | There is no stretch of dull seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture. |
| [`pixel.flash`](checks/pixel.flash.md) | FAIL | At no time do cells that make up more than a quarter of a 10 degree field of view, wherever in the frame it lies, each go through more than three flashes (pairs of opposing luminance changes of 0.10 or more, the darker state under 0.80) within one second. |
| [`pixel.freeze`](checks/pixel.freeze.md) | INFO | The picture does not stay still: the mean luma change from one decoded frame to the next is not under change for as long as still seconds. |
| [`pixel.held`](checks/pixel.held.md) | INFO | Where three pictures before one and three after it go by evenly and keep changing, that one does not stand over times as long as they usually do and extra seconds longer, unless it stands longer than pause seconds. |
| [`pixel.rest`](checks/pixel.rest.md) | INFO | A film of at least film seconds has a stretch of rest seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture. |
| [`pixel.still`](checks/pixel.still.md) | INFO | There is no stretch of still seconds or more in which, at every frame, the tiles whose mean luma is more than change levels away from what it was back seconds earlier are a single one, or make up less than share of the picture. |
| [`rig.length`](checks/rig.length.md) | FAIL | Every bone of a rig declared rigid keeps its rest length, up to the scale of the root. |
| [`rig.limit`](checks/rig.limit.md) | FAIL | A joint stays inside its declared limit. |
| [`rig.side`](checks/rig.side.md) | FAIL | Every joint of a rig declared rigid sits on the side of its parent where the rest pose has it, and is not mirrored. |
| [`rig.snap`](checks/rig.snap.md) | INFO | In no single pose does a joint turn, against its parent, over jump degrees away from the way between the pose before and the pose after, when without this one pose the movement is even to a quarter of that, and it is over over times what this joint does in the half second around. |
| [`rig.through`](checks/rig.through.md) | INFO | The line of an upper arm, a forearm, a thigh or a shin does not lie in a solid box so that it would have to be moved by more than deep times its own length to come out of it. |
| [`solid.overlap`](checks/solid.overlap.md) | FAIL | Two solids do not enter each other. |
| [`sound.click`](checks/sound.click.md) | FAIL | There is no step of 5 ms, but for a cut of the picture, in which one sample stands out of the line between its neighbours by more than the level of the film's own sound, and by over dB more than any sample does from 10 to 40 ms before and after it. |
| [`sound.clip`](checks/sound.clip.md) | FAIL | No channel holds samples samples or more on end that are all at or over the largest value of a 16-bit sample. |
| [`sound.cue`](checks/sound.cue.md) | FAIL | At each declared cue a sound begins no more than early seconds before and no more than late seconds after the picture. |
| [`sound.gap`](checks/sound.gap.md) | FAIL | After the sound has begun there is no stretch of gap seconds or more in which every step of 5 ms is more than under dB below the level of the film's own sound. |
| [`sound.length`](checks/sound.length.md) | FAIL | The sound track ends no more than apart seconds before or after the last picture. |
| [`sound.loud`](checks/sound.loud.md) | FAIL | The loudness of the whole sound, measured as in ITU-R BS.1770-4, lies between the limits of the loudness profile that was named, or no more than within LU from the target that was stated. |
| [`sound.peak`](checks/sound.peak.md) | FAIL | The true peak of the sound, measured with the samples and three points between each two of them, is nowhere over peak dBTP. |
| [`sound.start`](checks/sound.start.md) | FAIL | Within late seconds of the first picture there is a step of 5 ms that is no more than under dB below the level of the film's own sound. |
| [`sound.stop`](checks/sound.stop.md) | FAIL | There is no time, but for the end of the track and a cut of the picture, at which the level falls by fall dB within 20 ms and stays 20 dB down for away seconds, when the sound had been going on evenly for even seconds or its background goes with it. |
| [`spin.alias`](checks/spin.alias.md) | FAIL | A declared spin moves by less than half a repeat from one frame to the next, so it does not look still, slow or backwards. |
| [`text.contrast`](checks/text.contrast.md) | FAIL | Settled text that is meant to be read now has no tenth of its ink box on which its WCAG contrast ratio against what lies under it is under 3. |
| [`text.crop`](checks/text.crop.md) | FAIL | Text that rests and is settled lies inside every declared crop, but for tol, and so does, at some time, text that drifts through the picture. A side of the crop on the edge of the frame is no side. |
| [`text.font`](checks/text.font.md) | FAIL | The first font family named by a text is there, as far as the recording can tell. |
| [`text.hidden`](checks/text.hidden.md) | INFO | Settled text is not covered by solid layers painted later over 5 to 95 percent of its ink box. |
| [`text.last`](checks/text.last.md) | FAIL | When texts that came one after another leave together, each one that came after at least two of the others was settled for at least read seconds for each of its words. |
| [`text.overlap`](checks/text.overlap.md) | FAIL | Two different settled texts, neither of them faint nor a pale backdrop of the other, do not overlap by more than a quarter of the smaller font size, unless an opaque layer lies between them. |
| [`text.player`](checks/text.player.md) | FAIL | Text that rests and is settled does not reach more than tol, in both directions, into any declared part of the frame that a player draws over, and text that drifts through the picture is not in one all the time. |
| [`text.safe`](checks/text.safe.md) | FAIL | Text that rests and is settled lies inside the declared safe rectangle, and so does, at some time, text that drifts through the picture. |
| [`text.size`](checks/text.size.md) | FAIL | Settled text has a font size of at least min_share of the frame height. |
| [`text.time`](checks/text.time.md) | FAIL | A text that stays settled for a stretch of time has at most max_cps characters for each second of it. |
| [`texture.missing`](checks/texture.missing.md) | FAIL | Every texture of a material that is drawn did load. |
| [`touch.gap`](checks/touch.gap.md) | FAIL | A declared contact neither floats above what it stands on nor sinks into it. |
| [`touch.slide`](checks/touch.slide.md) | FAIL | A declared contact does not slide from where it landed, in the space of what it stands on. |
| [`view.frame`](checks/view.frame.md) | FAIL | A declared subject is in the picture: some of it (any), or all of it (whole). |
| [`view.hidden`](checks/view.hidden.md) | FAIL | At least min_visible of the silhouette of a declared subject, as far as it is in the frame, is not behind an opaque surface. |
| [`view.size`](checks/view.size.md) | FAIL | A declared subject is at least min_height of the frame tall. |
<!-- end of table -->

## Grades

- **FAIL** can be reported only when the check has a stated law, a unit test on a known-good and a known-bad film, and a property test against a slow second method. The runner lowers any finding above the grade of its law, and a test in the command line crate fails the build when a FAIL law lacks its three tests (`good_`, `bad_`, `prop_`).
- **INFO** is a fact worth a look, with no claim that it is wrong. `frame.seam`, `text.last`, `text.size`, `text.time` and seven checks of sound (`sound.peak`, `sound.clip`, `sound.start`, `sound.gap`, `sound.stop`, `sound.click`, `sound.length`) give INFO with their default limit, and FAIL only with a limit that you set yourself. `sound.loud` has no limit until you name one.
- **UNSURE**: the recording cannot settle the law, or a would-be FAIL lies within its own error bound. The reason is printed.
- **SKIP**: the film lacks what the check needs. A check that tested nothing is SKIP, never PASS.
- **PASS**: the check tested something and found nothing.

The verdict of a film is FAIL if any check failed, else UNSURE if any check is UNSURE, else PASS if any check gave PASS or INFO, else SKIP.

## Speed

Measured once on a shared machine, release build, all checks unless said otherwise. The films of the rows with `text.contrast` and `text.overlap` are made by [examples/many_texts.mjs](examples/many_texts.mjs), the others by a script that is not in the repository.

| film | time | memory |
|---|---|---|
| 2D, 36,000 frames, 30 operations with 8 texts each | 3.8 s | 483 MB |
| 3D, 36,000 frames, 20 moving solids | 6.8 s | 418 MB |
| 3D, 1,800 frames, one person with 18 joints | 0.02 s | 16 MB |
| 3D, 36,000 frames, one person with 18 joints and 20 solids | 3.6 s, of which `rig.through` 2.2 s | 572 MB |
| 2D, 1,800 frames, 1,000 particles and 3 texts | 2.5 s | 648 MB |
| 2D, 1,800 frames, 200 letters, each an operation of its own | 3.5 s | 194 MB |
| one minute of 1080 x 1920 video at 30 frames a second with two channels of sound | 3.1 s; without its sound 3.0 s, and 0.6 s less of processor time | 258 MB |
| 2D, 1 frame, 2,000 texts over each other, `text.contrast` alone | 0.4 s | 8 MB |
| the same, `text.overlap` alone | 0.3 s | 8 MB |
| 2D, 1 frame, 2,000 texts, `text.crop` alone with three crops | 0.03 s | |
| the same number, `text.player` alone with two parts | 0.02 s | |
