# box.contact

A declared contact rests without sliding. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/boxes.rs](../../crates/2d/src/boxes.rs).

Needs 2D operations (ops); declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

The lower edge of a lies on the upper edge of on, within gap, with a over it, and does not slide along it by more than slide, from the start to the end of the contact.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `gap` | 1 | px | a pixel off the ground is seen (choice); the contact line may set its own |
| `slide` | 1 | px | the same (choice); the contact line may set its own |
| `tol` | 0.5 | px | half a pixel: how far a may stand beside on before it is not over it (choice) |

Change one in video2proof.toml:

```toml
[check."box.contact"]
gap = 1
```

## Why a finding is right

The lower edge of a, the upper edge of on and the sides of both are linear in time between samples, and the landing position is the first sample of the contact. A box that changes its width keeps some point of its lower edge in place, unless both of its sides move the same way: so a has slid by at least the smaller movement of its sides, less the larger movement of the sides of on. Floating, sinking, standing beside and sliding are each a set of linear conditions, solved exactly up to rounding. The offset of the contact line is added to the lower edge of a.

## What it does not see

A subject of several operations is joined into one box, whose edges are straight between samples only when the same operation stays at the edge: in a sparse film give each part its own id. Only flat tops: the top of on is the top of its box, so a hill or a slope is not tested. Standing on a surface that tilts is not seen. A box that slides while it changes its width is told as the least it can have slid, which may be nothing. A disc that moves along may roll or slide, and its outline looks the same in both cases: UNSURE, unless the contact line sets slide to how far it may go. A walker that is meant to slide its feet should not be declared.

## How to fix a finding

Move a so that its lower edge meets the top of on, or end the contact before it lifts.

## Tests

- `good_box_contact` in `crates/2d/src/boxes.rs`: a film without the fault gives no finding.
- `bad_box_contact` in `crates/2d/src/boxes.rs`: a film with the fault gives it, at the right time.
- `prop_box_contact` in `crates/2d/src/boxes.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/box.contact__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/box.contact__bad.jsonl --only box.contact
FAIL  box.contact  0.100-1.000 s  line 4
      "ball" has slid 36.0 px along "road" since it landed, and was declared in contact (limit 1.0 px)
      fix: move a so that its lower edge meets the top of on, or end the contact before it lifts
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
