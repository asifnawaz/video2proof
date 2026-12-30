# pixel.held

No picture is held inside a move. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/held.rs](../../crates/2d/src/held.rs).

Needs decoded pixels (pixels). Without that the check is SKIP, not PASS.

## The law

Where three pictures before one and three after it go by evenly and keep changing, that one does not stand over times as long as they usually do and extra seconds longer, unless it stands longer than pause seconds.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `over` | 1.5 | times | a picture that is shown twice stands twice as long (choice) |
| `extra` | 0.025 | s | a repeat at 30 frames a second is 0.033 s, one at 60 is 0.017 s and hard to see (choice) |
| `pause` | 0.3 | s | a longer stop looks meant (choice) |
| `same` | 0.05 | of the change around | over what a codec makes of a repeated picture at its best. At 0.1 more repeats are found, and pictures that are only much alike as well (choice) |

Change one in video2proof.toml:

```toml
[check."pixel.held"]
over = 1.5
```

## Why a finding is right

A picture that differs from the one before by no more than 0.02 levels, or by less than same of the usual change within a quarter of a second (four in five are no larger), is that one shown again. What is left are pictures with their times. Evenly means that none of the six around stands over times as long as their median. The changes just before and just after must be a half to four times the usual one, so a thing that slows down, stops and starts again is no fault, and neither is a cut. Arithmetic on recorded numbers.

## What it does not see

INFO only: it cannot tell a dropped picture from a stop that is meant. A picture that is black or of one colour (its parts within 5 levels of 255) is no held picture. When more than a third of the pictures it can judge, five or more, stand too long at uneven distances, the film has no rhythm of its own, and the check is SKIP: so can a screen recording be, and so is a film that stumbles all the time. Animation in which every picture is shown twice or three times is even, and passes. A film of 24 pictures a second that was turned into 30 by repeats holds one picture in every 4, and that is told. A video that was coded again after the repeat, with a strong or a slow-moving picture, can differ by more than same there, and then the repeat is not seen. It sees the whole picture only: when one thing stumbles while the rest moves on, nothing is repeated. Under six even pictures around it nothing is said.

## How to fix a finding

Render the move again at the frame rate of the film, and look for frames that came late or twice.

## Tests

- `good_pixel_held` in `crates/2d/src/held.rs`: a film without the fault gives no finding.
- `bad_pixel_held` in `crates/2d/src/held.rs`: a film with the fault gives it, at the right time.
- `prop_pixel_held` in `crates/2d/src/held.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/pixel.held__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/pixel.held__bad.jsonl --only pixel.held
INFO  pixel.held  0.560-0.640 s  line 16
      one picture stands for 0.080 s inside a move in which 0.040 s is usual
      fix: render the move again at the frame rate of the film, and look for frames that came late or twice
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits, in three rounds, with a change to the program after the first and the second. The numbers are those of the last round. Its made films were new; the finished videos were the same in all three, so they are no fresh proof:

- 60 films made by a script (a steady pan, moves that ease in and out, a bouncing ball, drawing on twos, grain, drifting dots; five frame rates, two codecs): no finding. The same 60 with one stumble put in: all 60 found, at the right picture.
- 109 finished videos by other people: findings on 22. On 17 of them every finding was a picture that really came twice (7 videos), a gap in the times of the file, where nothing was repeated but the next picture came late (9), or both (1). On 5 at least one was wrong: the picture had changed a little. Two versions of one screen recording gave more than 30 findings each, since such a recording does not come evenly.
- 30 of those videos, coded again after a repeat had been put in: 21 found. A codec that has few bits left makes the repeat differ from its picture by up to 60 percent of the motion around it. So a pass of a video that was coded twice says little.

It adds nothing that can be measured to the time for a video: one minute took 2.8 s with it and without it.

With `same` at 0.1 more of these are found, 26 of 30, and there were wrong findings on 9 of the 109 videos and 2 of the 60 clean films.

## What the SKIP costs

After that last round a film without a rhythm of its own became SKIP, because of the two versions of the screen recording. Its limits (five pictures, a third) were set while looking at these same videos, so they are no proof of it. Of the 22 videos with findings 9 went silent. On 6 of those 9 every finding had been right, and is not told any more. 13 still have findings, wrong ones on 2. No stumble that was put into the made films or the videos was lost. A SKIP is no pass: its reason tells how many held pictures it saw, and of how many.

## Where the 5 levels of a plain picture come from

From 120 films made with ffmpeg: a moving picture, 0.3 s of black or one colour, a moving picture; four sizes, three frame rates, half of them with light grain; H.264, H.265, VP9, AV1 and MPEG-4, two or three qualities each. What a codec leaves of the picture before is in it. For each film the farthest that two tiles of a plain picture lie apart was taken. The middle film has 0, 95 of 100 are within 2.0, 99 of 100 within 4.3, and the farthest is 5.5. The rule was fixed before the first run: the 99th percentile, rounded up. On 120 new films 119 are within 5; the other has 5.9, in the first picture after the change.

So a very dim picture counts as plain: a square on black that is 5 levels brighter does, one that is 6 levels brighter does not.
