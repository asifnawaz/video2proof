# text.safe

Text inside the safe zone. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/text.rs](../../crates/2d/src/text.rs).

Needs 2D operations (ops); a safe rectangle: --profile, [safe] in video2proof.toml, or safe in the header. Without that the check is SKIP, not PASS.

## The law

Text that rests and is settled lies inside the declared safe rectangle, and so does, at some time, text that drifts through the picture.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `tol` | 0.5 | px | half a pixel: nobody can see less (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |
| `drift` | 0.005 | of frame height | text that moves further than this within hold is on its way, like a slide or credits (choice) |
| `stay` | 1 | s | text that drifts or shakes wholly inside the frame for this long is there to be read, not passing (choice) |

Change one in video2proof.toml:

```toml
[check."text.safe"]
tol = 0.5
```

## Why a finding is right

Box edges, clip edges and alpha are numbers in the recording, and straight lines between sparse samples. The time in which the visible part of the text passes one side of the rectangle is where a set of linear functions is above 0, which is solved exactly. The text rests at a time that lies in a stretch of hold seconds in which its left edge, middle or right edge, and its top, middle or bottom, keep within drift: the range of a path of straight lines over a sliding stretch is a set of linear conditions too. A text that never rests is a fault when it lies past one and the same side all the time it is drawn, for stay seconds or more, and never leaves the frame. The only error is rounding, 1e-9 of the largest coordinate.

## What it does not see

It trusts the ink box of the recording. Text that is fading, or wholly painted over, is not tested, and neither is text on the move that comes from outside the frame or is inside the safe rectangle at some time: a title that slides in, credits, a ticker. So a ticker under the buttons of an app is not found. Where a shape or picture may cover the text, or an effect is not known, the answer is UNSURE.

## How to fix a finding

Move the text in, make it smaller, or break the line.

## Tests

- `good_text_safe` in `crates/2d/src/text.rs`: a film without the fault gives no finding.
- `bad_text_safe` in `crates/2d/src/text.rs`: a film with the fault gives it, at the right time.
- `prop_text_safe` in `crates/2d/src/text.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.safe__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.safe__bad.jsonl --only text.safe
FAIL  text.safe  0.000-2.000 s  line 2
      "Platform 4" reaches 12.0 px past the bottom of the safe zone 64,268 952x980 (from the film)
      fix: move the text in, make it smaller, or break the line
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
