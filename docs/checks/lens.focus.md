# lens.focus

Subject in focus. Grade: **FAIL** (3D). Code: [crates/3d/src/view.rs](../../crates/3d/src/view.rs).

Needs a camera; nodes in the samples; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

A subject declared sharp has a part that is in focus.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `blur` | 0.0006666666666666666 | share of the diagonal | Carl Zeiss, Camera Lens News 1 (1997): 1/1000 of the format diagonal is the usual tolerance, and for the 35 mm format only 1/1500 is deemed tolerable. The stricter one is used |

Change one in video2proof.toml:

```toml
[check."lens.focus"]
blur = 0.0006666666666666666
```

## Why a finding is right

Thin lens: a point at depth S has a blur circle of |S - F| / S x f^2 / (N (F - f)), with F the focus distance, f the focal length and N the f-number. It shrinks steadily toward F from both sides, so the sharpest place in the bounds is the depth nearest to F. When even that is too soft, all of the subject is.

## What it does not see

Only the sharpest depth in the bounds is judged, so a face can be soft while an ear is sharp: declare the face. Without lens in the camera nothing is tested. Shift, breathing and other faults of a lens are left out.

## How to fix a finding

Put the focus distance on the subject, or use a higher f-number.

## Tests

- `good_lens_focus` in `crates/3d/src/view_tests.rs`: a film without the fault gives no finding.
- `bad_lens_focus` in `crates/3d/src/view_tests.rs`: a film with the fault gives it, at the right time.
- `prop_lens_focus` in `crates/3d/src/view_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/lens.focus__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/lens.focus__bad.jsonl --only lens.focus
FAIL  lens.focus  0.500-1.000 s  line 8
      "node:crate" is out of focus: focus at 2.750 m, its nearest part to that at 4.500 m, blur circle 1/272 of the diagonal (limit 1/1500), worst at 0.750 s
      fix: put the focus distance on the subject, or use a higher f-number
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
