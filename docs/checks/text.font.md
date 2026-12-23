# text.font

Every font that a text asks for did load. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/legible.rs](../../crates/2d/src/legible.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

The first font family named by a text is there, as far as the recording can tell.

## Limits

None of its own.

## Why a finding is right

A plain fact of the recording: the header lists each family and whether it is there. The canvas recorder finds out by measuring: a text set in the family and then in each of three plain fonts is as wide as in those fonts alone, for all of them, only when the family is not there. A text whose first family has loaded false was drawn in another face, with other widths, so every box and line break of it is suspect.

## What it does not see

A family that is not listed is not tested (the recorder did not say). One that is listed without loaded gives UNSURE. A family that is listed more than once has loaded when one of its lines says so. Only the first name of a stack is read. A font that comes with some systems and not with others (Georgia, Segoe UI and the like; the list is in the code) gives INFO: a stack that starts with it is written to fall back. Names are compared without regard to case.

## How to fix a finding

Load the font before recording, or name a font that is installed.

## Tests

- `good_text_font` in `crates/2d/src/legible.rs`: a film without the fault gives no finding.
- `bad_text_font` in `crates/2d/src/legible.rs`: a film with the fault gives it, at the right time.
- `prop_text_font` in `crates/2d/src/legible.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.font__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.font__bad.jsonl --only text.font
FAIL  text.font  0.000-1.000 s  line 2
      "Leaves at nine" is set in Inter, which was not there, so another font was drawn
      fix: load the font before recording, or name a font that is installed
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
