# box.opaque

A declared subject is not see-through. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/boxes.rs](../../crates/2d/src/boxes.rs).

Needs 2D operations (ops); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

The most opaque operation of a subject declared opaque has an alpha of at least 0.95, except for moments shorter than hold.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `alpha` | 0.95 | alpha | below this a background shows through (choice) |
| `hold` | 0.3 | s | a fade in or out is shorter than this (choice) |

Change one in video2proof.toml:

```toml
[check."box.opaque"]
alpha = 0.95
```

## Why a finding is right

The alpha of an operation is its own alpha times the alpha of its paint, a linear function of time between samples. A fault is every operation of the subject under the limit, where linear functions are all above 0: exact. For a gradient the largest stop counts, for an unknown paint the alpha of the operation alone, so a fault is real.

## What it does not see

The alpha of the operations is tested, not what is under them: a subject over a similar colour may be see-through and pass. Operations that are not drawn (alpha 0) count as see-through.

## How to fix a finding

Raise the alpha, or declare the subject without opaque if the fade is meant.

## Tests

- `good_box_opaque` in `crates/2d/src/boxes.rs`: a film without the fault gives no finding.
- `bad_box_opaque` in `crates/2d/src/boxes.rs`: a film with the fault gives it, at the right time.
- `prop_box_opaque` in `crates/2d/src/boxes.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/box.opaque__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/box.opaque__bad.jsonl --only box.opaque
FAIL  box.opaque  0.000-1.000 s  line 3
      "card" has an alpha of 0.50 at most, and was declared opaque (at least 0.95)
      fix: raise the alpha, or declare the subject without opaque if the fade is meant
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
