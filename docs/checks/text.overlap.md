# text.overlap

Two texts do not run into each other. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/legible.rs](../../crates/2d/src/legible.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

Two different settled texts, neither of them faint nor a pale backdrop of the other, do not overlap by more than a quarter of the smaller font size, unless an opaque layer lies between them.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `share` | 0.25 | of font size | tight lines share a few percent, letters collide well before a quarter (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |
| `faint` | 0.3 | alpha | a text that never gets over this alpha is decoration, such as a big pale number behind a heading (choice) |

Change one in video2proof.toml:

```toml
[check."text.overlap"]
share = 0.25
```

## Why a finding is right

The ink boxes (cut by their clips) move in straight lines between samples, and so do font sizes and alphas. Two boxes enter each other by the smaller of their overlaps along x and along y, and each overlap is the least of four linear functions of time; the fault, that this exceeds the share of one font size or of the other (that is, of the smaller) while both texts are settled, is two sets of linear conditions, solved exactly up to rounding (1e-9 of the largest coordinate). Whether a word lies in the box of its line, and whether the middle of a letter lies in the box of the other, are linear conditions too. A turned text has its four corners: two such texts are apart when a line along a side of one of them parts them, and as corners move in straight lines, one that parts them at two samples does so between them.

## What it does not see

The ink box is trusted, so a box wider than its letters gives a false overlap and the recorder must give ink. Not tested: a pair with the same string or the same id (a shadow); a text whose string is part of the other one and which lies in the box of the other (the spoken word of a caption, drawn again), so such a word over the wrong place of its own line is not found; two single letters of which neither has its middle in the box of the other (neighbours in a word); a faint text; a pale backdrop (at least 2.5 times as large, drawn first, with a contrast against its ground under the limit of text.contrast, while the text over it reads well), such as a big number behind a heading; whether the letters of two turned texts touch when their slanted boxes enter each other by more than that, which gives UNSURE. A solid layer painted between two texts hides their overlap; a layer that may hide it gives UNSURE.

## How to fix a finding

Move one of them, or end the first before the second appears.

## Tests

- `good_text_overlap` in `crates/2d/src/legible.rs`: a film without the fault gives no finding.
- `bad_text_overlap` in `crates/2d/src/legible.rs`: a film with the fault gives it, at the right time.
- `prop_text_overlap` in `crates/2d/src/legible.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.overlap__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.overlap__bad.jsonl --only text.overlap
FAIL  text.overlap  0.000-1.000 s  line 2
      "Leaves at nine" and "Platform 4" overlap by 41.0 px (90,343 360x41), and 16.0 px is the most for font sizes 96.0 and 64.0
      fix: move one of them, or end the first before the second appears
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
