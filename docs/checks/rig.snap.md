# rig.snap

No joint snaps away and back. Grade: **INFO** (3D). Code: [crates/3d/src/human.rs](../../crates/3d/src/human.rs).

Needs a rig. Without that the check is SKIP, not PASS.

## The law

In no single pose does a joint turn, against its parent, over jump degrees away from the way between the pose before and the pose after, when without this one pose the movement is even to a quarter of that, and it is over over times what this joint does in the half second around.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `jump` | 15 | degrees | a turn that is seen even when it lasts for one picture (choice) |
| `over` | 6 | times | a hand that shakes or a leg that runs does this again and again (choice) |

Change one in video2proof.toml:

```toml
[check."rig.snap"]
jump = 15
```

## Why a finding is right

The turn of a joint against its parent is one matrix by another. The middle of the shortest way between the pose before and the pose after is where the joint would be if it went on evenly, and the angle to it is measured. The same is then measured for the two poses beside it as if this one were not there. After a wrong key is taken out the rest is even, however fast the joint turns; a quick blow or a jump to a new pose is not. A pose that is recorded again is one pose, so the frame rate of the film does not matter.

## What it does not see

INFO only: a hit or a machine can do this. Poses further than 0.07 s apart are not judged, so 24 pictures a second drawn on twos are SKIP. A joint that jumps and stays is not seen, since that may be a new pose, and neither is one that stays away for two poses or more.

## How to fix a finding

Look for a wrong key, a flip of the solver at a straight joint, or two angles that are the same turn.

## Tests

- `good_rig_snap` in `crates/3d/src/human_tests.rs`: a film without the fault gives no finding.
- `bad_rig_snap` in `crates/3d/src/human_tests.rs`: a film with the fault gives it, at the right time.
- `prop_rig_snap` in `crates/3d/src/human_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/rig.snap__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/rig.snap__bad.jsonl --only rig.snap
INFO  rig.snap  1.000-1.050 s  line 24
      "RightLowerArm" of walker turns 46 degrees away for one pose and comes back, where 0.0 are usual
      fix: look for a wrong key, a flip of the solver at a straight joint, or two angles that are the same turn
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

It was tried on 30 December 2026 on 42 films that are not in the repository: 31 recordings of people (walking, dancing, climbing, sitting down, jumping; 20 of them were kept back and run once, after the last change of a rule) and 11 clips of the sample character of a game engine, at 30 to 33 poses a second, up to 20 s each. Faults were then put into copies of each film.

- Findings on 6 of the 42. On 1 recording the raw angles show the spikes, 15 to 27 degrees for one picture. On 2 clips of the game character the toes do it, by 19 to 21 degrees where 0.0 is usual. Of the last 20 recordings, 3 had one in a foot: 1 was there, and 2 were under the limit in the recording and grew when turns were made from its points, so they count as wrong.
- One joint turned by 40 degrees for one picture: 41 of 42 found. The one that was missed is in the clip of a side flip.
- 90 films made by a script (walking, side steps, turning, waving, squats, jumps, a walk drawn on twos, noise; nine rates from 12 to 120 pictures a second, three sizes from a leg of 0.05 to one of 86): no finding. Of the 80 at 15 pictures a second or more, 75 gave the one that was put in; 4 were drawn on twos and SKIP, and 1 was missed at 15.
- The first 11 recordings at their own rate, up to 120 pictures a second: findings on 3, all of them in the raw angles. One is a thumb that turns by 180 degrees for a single picture, which was gone when every fourth picture was taken.

The way it reads a joint was changed after the clips of the game character: their bones have a scale of 0.01, and the first version could not read them and said PASS. Now a joint that cannot be read is told, and the check is UNSURE. The limits were not changed. That the rest must be even to a quarter, and that a joint may be off square by 0.01, are choices that were made after looking at the first films.
