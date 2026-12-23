# box.hidden

A declared subject is not hidden. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/boxes.rs](../../crates/2d/src/boxes.rs).

Needs 2D operations (ops); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A subject declared with min_visible shows at least that share of its area in the frame, not painted over by later operations.

## Limits

None of its own.

## Why a finding is right

Every shape is cut into rectangles that it covers and small ones that its outline crosses, finer where the share comes near the limit. The frame is cut along all their edges, and a cell is hidden when a later opaque operation (a fill or image with alpha 1 everywhere, normal blend, no unknown effect) covers it. What an outline crosses, and what a layer of unknown paint may hide, is not counted as hidden, so a fault can only be real. The limit is the user's own number.

## What it does not see

Decided at the samples, a sample holding until the next. A subject that is a line, or has an effect that could not be written down, gives UNSURE. A translucent cover does not hide.

## How to fix a finding

Move the subject out from under what covers it, or draw the cover first.

## Tests

- `good_box_hidden` in `crates/2d/src/boxes.rs`: a film without the fault gives no finding.
- `bad_box_hidden` in `crates/2d/src/boxes.rs`: a film with the fault gives it, at the right time.
- `prop_box_hidden` in `crates/2d/src/boxes.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/box.hidden__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/box.hidden__bad.jsonl --only box.hidden
FAIL  box.hidden  0.000-1.000 s  line 3
      "sign" shows at most 38 percent of itself, and at least 60 percent was declared
      fix: move the subject out from under what covers it, or draw the cover first
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
