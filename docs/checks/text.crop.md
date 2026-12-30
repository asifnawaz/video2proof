# text.crop

A second crop leaves the text whole. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/text.rs](../../crates/2d/src/text.rs).

Needs 2D operations (ops); a second crop: [crop] in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

Text that rests and is settled lies inside every declared crop, but for tol, and so does, at some time, text that drifts through the picture. A side of the crop on the edge of the frame is no side.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `tol` | 0.001 | of frame height | two rows of 1920: a hair of the last letter (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |
| `drift` | 0.005 | of frame height | text that moves further than this within hold is on its way, like a slide or credits (choice) |
| `stay` | 1 | s | text that drifts or shakes wholly inside the frame for this long is there to be read, not passing (choice) |

Change one in video2proof.toml:

```toml
[check."text.crop"]
tol = 0.001
```

## Why a finding is right

The crop is the declared rectangle, or the largest one of the declared ratio in the middle of the frame. From there on it is the arithmetic of text.safe, once for each crop.

## What it does not see

It knows the crops that you declare and no others, and takes a ratio to be cut from the middle; where a service cuts elsewhere, declare the rectangle. A text that is left out of the crop as a whole is a finding too: when it may be missing there, waive it. What text.safe does not see is not seen here either: text on the move, and pictures of text.

## How to fix a finding

Move the text into the part that all crops share, or give the crop its own layout.

## Tests

- `good_text_crop` in `crates/2d/src/text.rs`: a film without the fault gives no finding.
- `bad_text_crop` in `crates/2d/src/text.rs`: a film with the fault gives it, at the right time.
- `prop_text_crop` in `crates/2d/src/text.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.crop__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.crop__bad.jsonl --only text.crop
skip  text.crop: needs a second crop: [crop] in video2proof.toml
SKIP  1 checks: 0 pass, 0 fail, 0 info, 0 unsure, 1 skip; 0 waived
Nothing was tested, so this says nothing about the film.
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026: on the 159 films with 2D operations in this repository, with the crops 4:5, 1:1 and 16:9. A second program in another language worked out every finding again from the lines of the film, and gave a verdict of its own for each text that never changes. There was no difference. No film by other people was at hand, since a finished video holds no text boxes.
