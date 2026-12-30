# text.player

No text under what the player draws. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/text.rs](../../crates/2d/src/text.rs).

Needs 2D operations (ops); the parts that a player draws over: [player] in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

Text that rests and is settled does not reach more than tol, in both directions, into any declared part of the frame that a player draws over, and text that drifts through the picture is not in one all the time.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `tol` | 0.005 | of frame height | the empty rim of a button or a line of text (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |
| `drift` | 0.005 | of frame height | text that moves further than this within hold is on its way, like a slide or credits (choice) |
| `stay` | 1 | s | text that drifts or shakes wholly inside the frame for this long is there to be read, not passing (choice) |

Change one in video2proof.toml:

```toml
[check."text.player"]
tol = 0.005
```

## Why a finding is right

Two rectangles overlap by more than tol when each edge of one lies more than tol past the opposite edge of the other: four linear functions of time, solved exactly between samples as in text.safe, once for each declared part.

## What it does not see

Which parts a player covers is for you to say. No rectangle is built in, since every app draws other buttons and changes them. The box of a text is tested, not its letters, so a box with an empty corner under a button is a finding. Text on the move is not tested, as in text.safe.

## How to fix a finding

Move the text clear of the part, or make it narrower.

## Tests

- `good_text_player` in `crates/2d/src/text.rs`: a film without the fault gives no finding.
- `bad_text_player` in `crates/2d/src/text.rs`: a film with the fault gives it, at the right time.
- `prop_text_player` in `crates/2d/src/text.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.player__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.player__bad.jsonl --only text.player
skip  text.player: needs the parts that a player draws over: [player] in video2proof.toml
SKIP  1 checks: 0 pass, 0 fail, 0 info, 0 unsure, 1 skip; 0 waived
Nothing was tested, so this says nothing about the film.
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026: on the 159 films with 2D operations in this repository, with a column on the right and a bar below as the parts of the player. A second program in another language worked out every finding again from the lines of the film, and gave a verdict of its own for each text that never changes. There was no difference. No film by other people was at hand, since a finished video holds no text boxes.
