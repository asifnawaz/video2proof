# text.hidden

Text is not partly covered. Grade: **INFO** (2D or pixels). Code: [crates/2d/src/legible.rs](../../crates/2d/src/legible.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

Settled text is not covered by solid layers painted later over 5 to 95 percent of its ink box.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `least` | 0.05 | of the ink box | under this the cover is an edge (choice) |
| `most` | 0.95 | of the ink box | over this the text is hidden, which is another matter (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |

Change one in video2proof.toml:

```toml
[check."text.hidden"]
least = 0.05
```

## Why a finding is right

Every layer is cut into rectangles that it covers and small ones that its outline crosses. Only what a solid layer covers for certain counts.

## What it does not see

INFO only: a cover may be meant (a text sliding in from under a card). Text with rings is not tested. A text that is covered whole is not seen, since it may wait there on purpose: declare it a subject with min_visible, and box.hidden finds it. A text drawn over a thing, or close beside it, is not seen here either: declare the two apart, and box.apart measures it.

## How to fix a finding

Draw the text last, or move the cover.

## Tests

- Golden film: `crates/2d/tests/golden/text.hidden__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.hidden__bad.jsonl --only text.hidden
INFO  text.hidden  0.000-1.000 s  line 2
      "Leaves at nine" is covered over 41 percent of its box by layers painted later
      fix: draw the text last, or move the cover
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
