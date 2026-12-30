# rig.through

No limb passes through a solid. Grade: **INFO** (3D). Code: [crates/3d/src/human.rs](../../crates/3d/src/human.rs).

Needs a rig; nodes in the samples. Without that the check is SKIP, not PASS.

## The law

The line of an upper arm, a forearm, a thigh or a shin does not lie in a solid box so that it would have to be moved by more than deep times its own length to come out of it.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `deep` | 0.1 | of the bone | 3 cm in a forearm, 4 in a thigh: a limb is more than that thick on each side of its line, so one that touches is not near it (choice) |

Change one in video2proof.toml:

```toml
[check."rig.through"]
deep = 0.1
```

## Why a finding is right

A line and a box are apart when they are apart along one of six directions: the three normals of the box, and the three that are square to the line and to an edge of it. The least overlap along them is the shortest way to pull the line out. The flesh around the bone is deeper in than the line.

## What it does not see

INFO only: a rig does not say how thick its limbs are, nor what is soft. Only nodes marked solid, and only as boxes. The limbs are found by the names of the joints, in any rig; hands, feet, the trunk, the head and rigs with other names are not looked at. A limb that only grazes a thing with its flesh is not seen, and with one sample per frame neither is one that passes between two frames. A thing that goes along with an end of the bone counts as carried and is left out, and so is a box that holds three quarters or more of the joints of all arms and legs, there or in half of the time in which it is seen, such as a car or a room. A thing that is held while both stand still is told like any other.

## How to fix a finding

Move the target of the hand or foot out of the thing, let the solver keep the elbow or knee on its near side, or take the mark solid off a thing that is soft or hollow.

## Tests

- `good_rig_through` in `crates/3d/src/human_tests.rs`: a film without the fault gives no finding.
- `bad_rig_through` in `crates/3d/src/human_tests.rs`: a film with the fault gives it, at the right time.
- `prop_rig_through` in `crates/3d/src/human_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/rig.through__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/rig.through__bad.jsonl --only rig.through
INFO  rig.through  0.850-1.450 s  line 22
      the left forearm of walker lies in "table": its bone is 0.060 m from coming out, 0.24 of its length (0.1 is the most), worst at 1.250 s
      fix: move the target of the hand or foot out of the thing, let the solver keep the elbow or knee on its near side, or take the mark solid off a thing that is soft or hollow
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

It was tried on 30 December 2026 on 43 films that are not in the repository: 31 recordings of people (walking, dancing, climbing, sitting down, jumping) and 12 clips of the sample character of a game engine, one of them a single pose. None of these came with solids, so a script put them in at random: a floor under each of them, four boxes that touch a limb and are taken away when its line would enter them, one that is fixed to a hand, and one of the width of a leg's length that goes along around the whole person. A second script, which tries 3,000 directions, decided whether a finding is there. 20 of the recordings were kept back and run once, after the last change of the rule.

- First run, on 23 of them: the box around the person was told in 17 films, each time they leaned out of it. The rule was changed: a box that holds most of the joints for half of its time is around them all the time.
- After that: 1 wrong in the 23, the single pose. Both forearms are outside the box, which then holds 8 of the 12 joints, and 9 are three quarters. None wrong in the 20 that were kept back.
- A board through a limb for 0.3 s, up to 50 degrees off square: 43 of 43 found, with the right limb.
- Told, and there by the second count: the thing in the hand goes into the person's own thigh in 3 films, and in 1 a person leans on a hand whose joint is up to 6 cm under the floor. Whether the recording or the place of the floor is off there is not known.
- Not tried: a person who sits on a solid or rests an arm on one, other than the floor. The boxes that touch were taken away as soon as the second count found a line in them, so they say nothing about that.
