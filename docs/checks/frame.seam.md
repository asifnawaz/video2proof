# frame.seam

Two backdrops meet without a line. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/seam.rs](../../crates/2d/src/seam.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

In the upper part of the frame no straight level line runs over most of the width, for hold seconds, at which one backdrop gives way to another whose colour is a little different.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `step` | 3.5 | CIE76 colour difference | an eye tells two colours side by side apart from about 2.3 (Mahy, Van Eycken and Oosterlinck 1994); half as much again is seen at once (choice). Two backdrops can be meant to differ, so this default only gives INFO. A FAIL needs the user's own number |
| `dark` | 5 | CIE76 colour difference | the step where both sides are darker than a CIE lightness of 25: a smaller one is lost on a common screen (choice) |
| `two` | 11 | CIE76 colour difference | from here on it reads as two things, such as a wall and a ceiling, and not as one that does not join (choice) |
| `share` | 0.85 | of the width | a line that things cover for more than the rest is not one line any more (choice) |
| `height` | 0.5 | of the frame height, from the top | further down a level line may be a horizon, and nothing in a film says which it is (choice) |
| `tall` | 0.2 | of the frame height | what is less tall is a band or a bar, not a backdrop (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |

Change one in video2proof.toml:

```toml
[check."frame.seam"]
step = 3.5
```

## Why a finding is right

A line can only lie where an operation ends or where a gradient changes at once, so these heights are the only ones that are looked at. Just above and just below each, in 40 places over the width, the operations are laid over each other on sRGB codes, as a canvas does. A place counts when both colours are known, the operation that shows on each side is a backdrop (as wide as the frame, and tall), and the difference lies between the limits. The answer is exact in each place; between two places nothing is looked at, so the share can be wrong by 1/40.

## What it does not see

Only level lines, and only in the upper part of the frame. A gradient that changes fast, but not at once, is not reported, and neither is a line between two backdrops that differ by more than two. A place where a text lies, or a thing that is no backdrop, does not count, and an unknown paint, an unknown blend mode or a clip that the recorder could not write down makes a place unknown: with enough of them the answer is UNSURE. When more than one line is in the picture, the strongest is named. A flat design with two close tones that meet on purpose is reported too.

## How to fix a finding

Give both backdrops the same colour where they meet, or let one gradient run over both.

## Tests

- `good_frame_seam` in `crates/2d/src/seam.rs`: a film without the fault gives no finding.
- `bad_frame_seam` in `crates/2d/src/seam.rs`: a film with the fault gives it, at the right time.
- `prop_frame_seam` in `crates/2d/src/seam.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/frame.seam__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/frame.seam__bad.jsonl --only frame.seam
INFO  frame.seam  0.000-1.000 s  line 2
      a level line at y 700 runs over the backdrop: #96bedc above it and #9ec8e8 below it differ by 3.7 (3.5 is seen)
      fix: give both backdrops the same colour where they meet, or let one gradient run over both
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
